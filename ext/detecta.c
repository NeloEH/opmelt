/* Detector de cuellos de botella (opmelt.detecta=<archivo>, apagado por defecto). Sirve para cualquier aplicacion PHP y no cambia lo que hace.
   Apunta dos cosas por peticion, siempre con la pila de funciones PHP:
   - CPU: cada periodo de CPU del proceso (5 ms) una senal mira que se esta ejecutando;
   - esperas: en las funciones internas que hablan con fuera (base de datos, red, disco, sleep, bloqueo de sesion) se mide el reloj menos la CPU.
   Las pilas iguales de una peticion se suman, asi que el archivo crece poco; al llegar a opmelt.detecta_mb se deja de apuntar.
   No se guardan consultas, argumentos ni valores. De la direccion quedan la ruta, con numeros, correos, claves largas y lo que sigue a palabras como
   «reset» o «token» cambiados por «#», y los nombres de los parametros. Un nombre corriente en la ruta (/usuarios/alicia) si queda.
   Lo lee detector/informe.php. El muestreador fino, por instruccion y con simbolos del motor, es muestra.c. */
#ifndef _GNU_SOURCE
# define _GNU_SOURCE
#endif
#ifdef HAVE_CONFIG_H
# include "config.h"
#endif
#include "php.h"
#include "SAPI.h"
#include "zend_compile.h"
#include "zend_extensions.h"
#include "zend_fibers.h"
#include "zend_frameless_function.h"
#include "zend_gc.h"
#include "zend_ini.h"
#include "zend_observer.h"
#include "php_streams.h"
#include "ext/standard/file.h"
#include <ctype.h>
#include <errno.h>
#include <signal.h>
#include <stdarg.h>
#include <time.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <ucontext.h>
#include <unistd.h>
#include "detecta.h"

#define PROF 96            /* marcos por pila, desde la funcion en curso hacia fuera */
#define NPILA 4096         /* pilas distintas por peticion */
#define NTPILA 8192
#define NFIJA 16384        /* funciones que viven lo que el proceso: internas y las de la cache de OPcache */
#define NPET 2048          /* funciones que solo viven esta peticion (sin OPcache) */
#define NVISTA 65536       /* pilas ya escritas por este proceso: despues solo se escribe su clave */
typedef struct { const void *a, *b; uint32_t linea, texto; uint8_t tipo, impresa; } funcion;   /* tipo: 'c' en la cache de OPcache, 'u' fuera de ella, 'i' interna, 'a' archivo que se esta compilando; 0 = hueco */
typedef struct { uint32_t h, linea, cuenta; uint64_t espera; uint8_t cat, carga, n; int32_t f[PROF]; } pila;
typedef struct { char *t; uint32_t n, max; } textos;
static funcion *fija, *pet; static textos tx_fija, tx_pet; static pila *pilas; static uint16_t *tabla; static uint32_t n_pilas, n_pet;
static int fd = -1, hueco = -1; static long periodo_us = 5000; static off_t limite = 64l << 20, fin_propio;
static int num_senal; static bool bloqueada; static pid_t pid_timer; static timer_t reloj; static bool hay_reloj, lleno, cabecera; static unsigned peticion; static char id[40];
static volatile sig_atomic_t activo, ocupado, perdidas, tarde, muestras, sin_nombre;
static uint64_t t_reloj, t_cpu, dentro, *vista; static unsigned long cambios_fibra;
static char via[1400]; static uint32_t n_via;   /* la direccion de la peticion, ya sin datos */
static struct { char *t; size_t n, max; bool mal; } sal;   /* lo que se va a escribir: memoria aparte, para no gastar la de la peticion (memory_limit) */

static uint64_t ns(clockid_t c) { struct timespec t; clock_gettime(c, &t); return (uint64_t) t.tv_sec * 1000000000u + (uint64_t) t.tv_nsec; }
static uint32_t mezcla(uint64_t x) { x *= 0x9E3779B97F4A7C15ull; return (uint32_t) (x >> 32); }

static void pon(const char *f, ...) {
	if (sal.mal) return;
	for (int k = 0; k < 2; k++) {
		va_list a; va_start(a, f); int n = vsnprintf(sal.t ? sal.t + sal.n : NULL, sal.max - sal.n, f, a); va_end(a);
		if (n < 0) break;
		if (sal.n + (size_t) n < sal.max) { sal.n += (size_t) n; return; }
		size_t m = (sal.max ? sal.max : 65536) * 2; while (m <= sal.n + (size_t) n) m *= 2;
		char *t = m > (16u << 20) ? NULL : realloc(sal.t, m); if (!t) break;
		sal.t = t; sal.max = m;
	}
	sal.mal = true;
}

/* ---- Tablas. Se tocan desde la senal: memoria fija, sin reservar nada, y los nombres se copian (los de una peticion pueden desaparecer antes de volcarlos). ---- */
static bool copia(textos *t, const char *s, size_t n) {
	if (n > 400) n = 400;
	if (t->n + n + 1 > t->max) return false;
	for (size_t i = 0; i < n; i++) { unsigned char c = (unsigned char) s[i]; t->t[t->n++] = c < 32 || c == 127 ? '?' : (char) c; }
	t->t[t->n] = 0; return true;
}
static int32_t busca(const void *a, const void *b, uint32_t linea, uint8_t tipo, const zend_class_entry *ce, const zend_string *nombre, const zend_string *archivo) {
	bool f = tipo != 'u' && tipo != 'a'; funcion *t = f ? fija : pet; uint32_t max = f ? NFIJA : NPET, h = mezcla((uintptr_t) a ^ ((uintptr_t) b << 7) ^ linea); textos *x = f ? &tx_fija : &tx_pet;
	for (uint32_t k = 0; k < 64; k++) {
		uint32_t j = (h + k) % max; funcion *e = &t[j];
		if (e->tipo == tipo && e->a == a && e->b == b && e->linea == linea) return (int32_t) (f ? j : j | 1u << 20);
		if (e->tipo) continue;
		uint32_t ini = x->n;
		if ((ce && ce->name && !(copia(x, ZSTR_VAL(ce->name), ZSTR_LEN(ce->name)) && copia(x, "::", 2))) || !(nombre ? copia(x, ZSTR_VAL(nombre), ZSTR_LEN(nombre)) : copia(x, "{main}", 6))) { x->n = ini; sin_nombre++; return -1; }
		x->n++;
		if (!(archivo ? copia(x, ZSTR_VAL(archivo), ZSTR_LEN(archivo)) : copia(x, "-", 1))) { x->n = ini; sin_nombre++; return -1; }
		x->n++;
		e->a = a; e->b = b; e->linea = linea; e->texto = ini; e->impresa = 0; e->tipo = tipo; if (!f) n_pet++;
		return (int32_t) (f ? j : j | 1u << 20);
	}
	sin_nombre++; return -1;   /* tabla llena */
}
/* El codigo de un include o de un eval() se libera un instante antes de que Zend cambie de marco (zend_leave_helper): si la senal cae ahi, f ya no es de nadie.
   Con «dudoso» solo se leen los campos que siguen intactos en ese instante, y de lo que apuntan solo se usa lo que esta en la cache de OPcache, que no se libera. */
static int32_t de_funcion(const zend_function *f, bool dudoso) {
	if (dudoso) { const zend_op_array *o = &f->op_array; return o->refcount ? -1 : busca(o->opcodes, NULL, o->line_start, 'c', NULL, NULL, o->filename); }
	if (ZEND_USER_CODE(f->type)) { const zend_op_array *o = &f->op_array; return busca(o->opcodes, o->function_name, o->line_start, o->refcount ? 'u' : 'c', o->scope, o->function_name, o->filename); }
	if (f->common.fn_flags & ZEND_ACC_CALL_VIA_TRAMPOLINE || !f->common.function_name) return -1;
	return busca(f->common.scope, f->common.function_name, 0, 'i', f->common.scope, f->common.function_name, NULL);
}
/* Suma una muestra o una espera a la pila que empieza en ex. primero: funcion interna sin marco propio (llamada «frameless»), o -2 si no hay. */
static void apunta(const zend_execute_data *ex, uint8_t cat, int32_t primero, const zend_op *op, uint64_t espera, bool dudoso) {
	static pila p;   /* solo se usa con «ocupado» puesto o dentro de la senal */
	p.n = 0; p.cat = cat; p.linea = 0; p.carga = EG(in_autoload) && zend_hash_num_elements(EG(in_autoload)) > 0;
	uint32_t h = cat * 31u + p.carga; int vistos = 0;
	if (primero != -2) { p.f[p.n++] = primero; h = mezcla(((uint64_t) h << 32) | (uint32_t) primero); }
	bool usuario = false;
	for (const zend_execute_data *e = ex; e && p.n < PROF && vistos++ < 512; e = e->prev_execute_data) {
		if (!e->func) continue;
		bool d = dudoso && e == ex;
		if (!usuario && (d ? op != NULL : ZEND_USER_CODE(e->func->type))) { usuario = true; const zend_op *o = e == ex && op ? op : e->opline; const zend_op_array *oa = &e->func->op_array; if (o >= oa->opcodes && o < oa->opcodes + oa->last) p.linea = o->lineno; }
		int32_t f = de_funcion(e->func, d); p.f[p.n++] = f; h = mezcla(((uint64_t) h << 32) | (uint32_t) f);
	}
	h = mezcla(((uint64_t) h << 32) | p.linea);
	for (uint32_t k = 0; k < 64; k++) {
		uint16_t *t = &tabla[(h + k) % NTPILA];
		if (!*t) {
			if (n_pilas >= NPILA) break;
			pila *q = &pilas[n_pilas]; memcpy(q, &p, offsetof(pila, f) + p.n * sizeof *p.f); q->h = h; q->cuenta = 1; q->espera = espera; *t = (uint16_t) ++n_pilas; return;
		}
		pila *q = &pilas[*t - 1];
		if (q->h == h && q->cat == cat && q->carga == p.carga && q->linea == p.linea && q->n == p.n && !memcmp(q->f, p.f, p.n * sizeof *p.f)) { q->cuenta++; q->espera += espera; return; }
	}
	perdidas++;
}

/* ---- CPU ---- */
static bool de_calculo(uint8_t c) {   /* instrucciones que un compilador a codigo nativo sabe hacer sin llamar a PHP cuando son numeros */
	switch (c) {
		case ZEND_ADD: case ZEND_SUB: case ZEND_MUL: case ZEND_DIV: case ZEND_MOD: case ZEND_SL: case ZEND_SR: case ZEND_BW_OR: case ZEND_BW_AND: case ZEND_BW_XOR: case ZEND_BW_NOT:
		case ZEND_IS_IDENTICAL: case ZEND_IS_NOT_IDENTICAL: case ZEND_IS_EQUAL: case ZEND_IS_NOT_EQUAL: case ZEND_IS_SMALLER: case ZEND_IS_SMALLER_OR_EQUAL: case ZEND_BOOL: case ZEND_BOOL_NOT:
		case ZEND_JMP: case ZEND_JMPZ: case ZEND_JMPNZ: case ZEND_JMPZ_EX: case ZEND_JMPNZ_EX: case ZEND_ASSIGN: case ZEND_ASSIGN_OP: case ZEND_QM_ASSIGN:
		case ZEND_PRE_INC: case ZEND_PRE_DEC: case ZEND_POST_INC: case ZEND_POST_DEC: case ZEND_CAST: return true;
	}
	return false;
}
static bool es_numero(const zend_execute_data *ex, const zend_op *op, uint8_t t, znode_op n) {   /* o no es operando; un texto o un array en un bucle no es «de numeros» */
	if (!(t & (IS_CONST | IS_CV | IS_TMP_VAR | IS_VAR))) return true;
	uint8_t k = Z_TYPE_P(t == IS_CONST ? RT_CONSTANT(op, n) : ZEND_CALL_VAR(ex, n.var)); return k <= IS_DOUBLE;
}
static bool en_bucle(const zend_op_array *oa, const zend_op *op) {   /* hay un salto hacia atras, desde aqui o mas adelante, que vuelve a esta instruccion o antes */
	const zend_op *fin = oa->opcodes + oa->last; if (fin - op > 4000) fin = op + 4000;
	for (const zend_op *o = op; o < fin; o++) { const zend_op *d;
		if (o->opcode == ZEND_JMP) d = OP_JMP_ADDR(o, o->op1);
		else if (o->opcode == ZEND_JMPZ || o->opcode == ZEND_JMPNZ || o->opcode == ZEND_JMPZ_EX || o->opcode == ZEND_JMPNZ_EX) d = OP_JMP_ADDR(o, o->op2);
		else continue;
		if (d <= op && d >= oa->opcodes) return true; }
	return false;
}
static void senal(int s, siginfo_t *si, void *uc_) {
	(void) s; (void) si; (void) uc_;
	if (!activo) { tarde++; return; }
	muestras++;
	if (ocupado) { perdidas++; return; }
	int e0 = errno;
	const zend_execute_data *ex = EG(current_execute_data); zend_gc_status gc; zend_gc_get_status(&gc);
	const zend_op *op = NULL; uint8_t cat = 'x'; int32_t primero = -2; bool compila = CG(in_compilation), dudoso = false;
	if (ex && ex->func) {
		dudoso = !compila && (ZEND_CALL_INFO(ex) & (ZEND_CALL_CODE | ZEND_CALL_TOP)) == ZEND_CALL_CODE;
		/* Las funciones temporales ($cierre->__invoke(), ganchos de propiedades) tambien se liberan un instante antes de que Zend quite su puntero. El gestor de memoria
		   pone entonces al principio la direccion del siguiente hueco, multiplo de 8, donde estaba el tipo (1, 2 o 4): con otro valor, ese marco se salta. */
		uint8_t tipo = dudoso ? ZEND_USER_FUNCTION : ex->func->type;
		if (tipo != ZEND_INTERNAL_FUNCTION && tipo != ZEND_USER_FUNCTION && tipo != ZEND_EVAL_CODE) { cat = 'i'; primero = -1; ex = ex->prev_execute_data; }
		else if (tipo == ZEND_INTERNAL_FUNCTION) cat = 'i';
		else {
			const zend_op_array *oa = &ex->func->op_array; op = ex->opline;
#ifdef __x86_64__   /* en la VM hibrida la instruccion en curso va en %r15 y EX(opline) puede quedarse atras (ver muestra.c) */
			const ucontext_t *uc = uc_; const zend_op *r15 = (const zend_op *) uc->uc_mcontext.gregs[REG_R15];
			if ((const zend_execute_data *) uc->uc_mcontext.gregs[REG_R14] == ex && r15 >= oa->opcodes && r15 < oa->opcodes + oa->last && ((uintptr_t) r15 - (uintptr_t) oa->opcodes) % sizeof(zend_op) == 0) op = r15;
#endif
			cat = 'u';
			if (!op || op < oa->opcodes || op >= oa->opcodes + oa->last || (dudoso && oa->refcount)) op = NULL;
			else if (op->opcode >= ZEND_FRAMELESS_ICALL_0 && op->opcode <= ZEND_FRAMELESS_ICALL_3) { cat = 'i'; primero = de_funcion(ZEND_FLF_FUNC(op), false); }
			else if (op->opcode == ZEND_INCLUDE_OR_EVAL) cat = 'n';
			else if (op->opcode == ZEND_DECLARE_CLASS || op->opcode == ZEND_DECLARE_CLASS_DELAYED || op->opcode == ZEND_DECLARE_ANON_CLASS) cat = 'd';
			else if (de_calculo(op->opcode) && es_numero(ex, op, op->op1_type, op->op1) && (op->opcode == ZEND_JMP || es_numero(ex, op, op->op2_type, op->op2)) && en_bucle(oa, op)) cat = 'b';
		}
	}
	if (compila) { cat = 'c'; const zend_string *a = CG(compiled_filename); if (a) primero = busca(a, NULL, 0, 'a', NULL, a, NULL); } else if (gc.active) cat = 'g';
	apunta(ex, cat, primero, op, 0, dudoso);
	errno = e0;
}

/* ---- Esperas ---- */
static const char *const esperan[] = { "mysqli_query", "mysqli_real_query", "mysqli_multi_query", "mysqli_execute_query", "mysqli_prepare", "mysqli_stmt_prepare", "mysqli_stmt_execute", "mysqli_execute", "mysqli_connect",
	"mysqli_real_connect", "mysqli_commit", "mysqli_begin_transaction", "mysqli_autocommit", "mysqli_store_result", "pg_connect", "pg_pconnect", "pg_query", "pg_query_params", "pg_prepare", "pg_execute", "pg_get_result", "sqlsrv_connect", "sqlsrv_query",
	"sqlsrv_execute", "oci_connect", "oci_execute", "curl_exec", "curl_multi_exec", "curl_multi_select", "fsockopen", "pfsockopen", "stream_socket_client", "stream_socket_enable_crypto", "stream_select", "socket_connect",
	"socket_recv", "socket_recvfrom", "socket_recvmsg", "socket_read", "socket_send", "socket_sendto", "socket_sendmsg", "socket_write", "socket_accept", "socket_select", "sem_acquire", "msg_receive", "msg_send", "pcntl_sigtimedwait", "pcntl_sigwaitinfo", "file_get_contents", "file_put_contents", "file", "fopen", "fclose", "fread", "fgets", "fgetc", "fwrite", "fflush", "readfile", "stream_get_contents", "stream_copy_to_stream", "copy", "flock", "session_start",
	"session_write_close", "session_regenerate_id", "sleep", "usleep", "time_nanosleep", "exec", "shell_exec", "system", "passthru", "proc_open", "proc_close", "popen", "pclose", "mail", "gethostbyname", "gethostbynamel", "dns_get_record", "dns_check_record",
	"get_headers", "getimagesize", "pdo::__construct", "pdo::connect", "pdo::exec", "pdo::query", "pdo::prepare", "pdo::begintransaction", "pdo::commit", "pdo::rollback", "pdostatement::execute", "pdostatement::nextrowset", "mysqli::__construct",
	"mysqli::real_connect", "mysqli::connect", "mysqli::query", "mysqli::real_query", "mysqli::multi_query", "mysqli::execute_query", "mysqli::prepare", "mysqli::commit", "mysqli::begin_transaction", "mysqli_stmt::prepare", "mysqli_stmt::execute",
	"sqlite3::exec", "sqlite3::query", "sqlite3stmt::execute", "soapclient::__dorequest", "splfileobject::flock", NULL };
static const char *const clases[] = { "redis", "rediscluster", "redissentinel", "relay\\relay", "memcached", "memcache", "mongodb\\driver\\manager", "mongodb\\driver\\server", "amqpconnection", "amqpqueue", "amqpexchange", NULL };   /* todos sus metodos */

static bool de_archivo(const char *n) { return n[0] == 'f' || !strncmp(n, "stream_get", 10) || !strncmp(n, "readfile", 8); }   /* file*, fopen, fread, fgets, fwrite, fclose, flock... */
static bool en_memoria(const zend_execute_data *ex) {   /* php://memory y php://temp nunca esperan: hay codigo que escribe asi miles de veces por pagina */
	if (!ZEND_CALL_NUM_ARGS(ex)) return false;
	const zval *z = ZEND_CALL_ARG(ex, 1); if (Z_TYPE_P(z) != IS_RESOURCE || (Z_RES_P(z)->type != php_file_le_stream() && Z_RES_P(z)->type != php_file_le_pstream())) return false;
	const php_stream *s = Z_RES_P(z)->ptr; if (s && s->ops == &php_stream_temp_ops && s->abstract) s = *(php_stream *const *) s->abstract;   /* php://temp guarda dentro otro: en memoria, o en un archivo cuando crece */
	return s && s->ops == &php_stream_memory_ops;
}
static void mide(INTERNAL_FUNCTION_PARAMETERS) {
	zif_handler zend = (zif_handler) execute_data->func->internal_function.reserved[hueco];
	if (!activo || en_memoria(execute_data)) { zend(INTERNAL_FUNCTION_PARAM_PASSTHRU); return; }
	unsigned long fibra = cambios_fibra; uint64_t antes = dentro, r = ns(CLOCK_MONOTONIC), c = ns(CLOCK_THREAD_CPUTIME_ID); dentro = 0;
	zend(INTERNAL_FUNCTION_PARAM_PASSTHRU);
	r = ns(CLOCK_MONOTONIC) - r; c = ns(CLOCK_THREAD_CPUTIME_ID) - c;
	if (fibra != cambios_fibra) { dentro = antes; return; }   /* mientras tanto corrio otra fibra: este tiempo no es solo de esta llamada */
	uint64_t w = r > c ? r - c : 0, propia = w > dentro ? w - dentro : 0;   /* una sesion guardada en base de datos espera dentro de otra espera: no se cuenta dos veces */
	dentro = antes + w;
	if (!activo || (propia < 20000 && !execute_data->func->common.scope && de_archivo(ZSTR_VAL(execute_data->func->common.function_name)))) return;   /* leer un archivo que ya esta en memoria no es esperar */
	ocupado = 1; apunta(execute_data, 'e', -2, NULL, propia, false); ocupado = 0;
}
/* Las que vuelven antes de tiempo, o con error, si llega una senal: la nuestra espera a que terminen. */
static void mide_quieto(INTERNAL_FUNCTION_PARAMETERS) {
	sigset_t b, v; sigemptyset(&b); sigaddset(&b, num_senal); sigprocmask(SIG_BLOCK, &b, &v);
	bool antes = bloqueada; bloqueada = true; mide(INTERNAL_FUNCTION_PARAM_PASSTHRU); bloqueada = antes;
	sigprocmask(SIG_SETMASK, &v, NULL);
}
static void cambia(zend_function *f) {
	if (f->type != ZEND_INTERNAL_FUNCTION || !f->internal_function.handler || f->internal_function.handler == mide || f->internal_function.handler == mide_quieto || f->common.fn_flags & ZEND_ACC_ABSTRACT) return;
	f->internal_function.reserved[hueco] = (void *) f->internal_function.handler; const char *n = ZSTR_VAL(f->common.function_name);
	f->internal_function.handler = !f->common.scope && (strstr(n, "sleep") || strstr(n, "_select") || !strncmp(n, "socket_", 7) || !strncmp(n, "sem_", 4) || !strncmp(n, "msg_", 4) || !strncmp(n, "pcntl_", 6)) ? mide_quieto : mide;
}
static void otra_fibra(zend_fiber_context *a, zend_fiber_context *b) { (void) a; (void) b; cambios_fibra++; }
/* Antes de crear los procesos hijos y de compilar nada: las clases de usuario que hereden de PDO o Redis se llevan ya el manejador cambiado. */
void detecta_envuelve(void) {
	if (fd < 0 || (hueco = zend_get_resource_handle("opmelt")) < 0) return;
	zend_function *f; zend_class_entry *ce; char b[200]; zend_observer_fiber_switch_register(otra_fibra);
	for (int i = 0; esperan[i]; i++) if (!strchr(esperan[i], ':') && (f = zend_hash_str_find_ptr(CG(function_table), esperan[i], strlen(esperan[i])))) cambia(f);
	ZEND_HASH_FOREACH_PTR(CG(class_table), ce) {
		if (ce->type != ZEND_INTERNAL_CLASS) continue;
		ZEND_HASH_MAP_FOREACH_PTR(&ce->function_table, f) {
			if (!f->common.scope) continue;
			snprintf(b, sizeof b, "%s::%s", ZSTR_VAL(f->common.scope->name), ZSTR_VAL(f->common.function_name)); for (char *p = b; *p; p++) *p = (char) tolower((unsigned char) *p);
			for (int i = 0; esperan[i]; i++) if (!strcmp(b, esperan[i])) cambia(f);
			char *d = strstr(b, "::"); if (d) *d = 0;
			for (int i = 0; clases[i]; i++) if (!strcmp(b, clases[i])) cambia(f);
		} ZEND_HASH_FOREACH_END();
	} ZEND_HASH_FOREACH_END();
}

/* ---- Una peticion ---- */
static void letra(char c) { if (n_via < sizeof via - 1) via[n_via++] = c; }
static void letras(const char *t) { while (*t) letra(*t++); }
/* La ruta sin datos: queda en «#» un tramo con solo cifras, con «@» o «%», largo y sin separadores o con cifras (claves), y el que sigue a una palabra de claves. */
static bool es_clave(const char *p, size_t n, bool tras) {
	size_t cifras = 0, sep = 0; for (size_t i = 0; i < n; i++) { if (p[i] == '@' || p[i] == '%') return true; cifras += isdigit((unsigned char) p[i]) != 0; sep += strchr("-_.", p[i]) != NULL; }
	return tras || cifras == n || (n >= 20 && (cifras >= 4 || !sep));
}
static bool de_claves(const char *p, size_t n) {
	static const char *const w[] = { "reset", "token", "invite", "invitation", "verify", "activate", "confirm", "unsubscribe", "key", "auth", "session", "share", "download", NULL };
	for (int i = 0; w[i]; i++) if (n == strlen(w[i]) && !strncasecmp(p, w[i], n)) return true;
	return false;
}
void detecta_ruta(void) {   /* al empezar la peticion, antes de que la aplicacion gaste su memoria */
	if (!activo) return;
	n_via = 0; const char *m = SG(request_info).request_method, *u0; char *ru = m ? sapi_getenv("REQUEST_URI", sizeof "REQUEST_URI" - 1) : NULL;
	if (!m) { letras("CLI "); u0 = SG(request_info).path_translated ? SG(request_info).path_translated : "-"; }
	else { letras(m); letra(' '); char *h = sapi_getenv("HTTP_HOST", sizeof "HTTP_HOST" - 1); for (int i = 0; h && h[i] && i < 80; i++) letra(isalnum((unsigned char) h[i]) || strchr(".:-", h[i]) ? h[i] : '?'); if (h) efree(h);
		u0 = ru && *ru ? ru : SG(request_info).request_uri ? SG(request_info).request_uri : "/"; }
	const char *q = m ? strchr(u0, '?') : NULL, *fin = q ? q : u0 + strlen(u0); if (fin - u0 > 600) fin = u0 + 600;
	bool tras = false;
	for (const char *p = u0; p < fin;) {
		if (*p == '/') { letra('/'); p++; continue; }
		const char *e = p; while (e < fin && *e != '/') e++;
		if (m && es_clave(p, (size_t) (e - p), tras)) letra('#'); else for (const char *c = p; c < e; c++) letra((unsigned char) *c < 32 || *c == 127 ? '?' : *c);
		if (m && de_claves(p, (size_t) (e - p))) tras = true;
		p = e;
	}
	/* de los parametros, solo el nombre, y solo si lleva «=»: uno suelto puede ser una clave */
	if (q) { int n = 0; q++; while (*q && n < 6) { size_t l = strcspn(q, "=&"); if (q[l] == '=' && l && l <= 30) { letra(n++ ? '&' : '?'); if (es_clave(q, l, false)) letra('#'); else for (size_t i = 0; i < l; i++) letra(isalnum((unsigned char) q[i]) || strchr("_-.", q[i]) ? q[i] : '?'); } q += strcspn(q, "&"); if (*q) q++; } }
	if (ru) efree(ru);
}
static void una_funcion(int32_t k) {
	if (k < 0) return;
	funcion *f = k & 1 << 20 ? &pet[k & ~(1 << 20)] : &fija[k]; if (f->impresa) return;
	f->impresa = 1; const char *n = (k & 1 << 20 ? tx_pet.t : tx_fija.t) + f->texto;
	pon("F\t%s\t%d\t%c\t%s\t%s\t%u\n", id, k, f->tipo, n, n + strlen(n) + 1, f->linea);
}
static void marcos(const pila *p) { for (int j = 0; j < p->n; j++) pon(j ? ",%d" : "%d", p->f[j]); }
/* Clave de una pila ya escrita (la escribe la primera vez), o 0 si va entera: las que llevan funciones fuera de OPcache cambian de numero en cada peticion. */
static uint64_t clave(const pila *p) {
	uint64_t h = 0xcbf29ce484222325ull;
	for (int j = 0; j < p->n; j++) { if (p->f[j] >= 0 && p->f[j] & 1 << 20) return 0; h = (h ^ (uint32_t) p->f[j]) * 0x100000001b3ull; h ^= h >> 29; }
	if (p->n < 4 || !h) return 0;
	for (uint32_t k = 0; k < 32; k++) { uint64_t *v = &vista[(mezcla(h) + k) % NVISTA];
		if (*v == h) return h;
		if (!*v) { *v = h; pon("S\t%s\t%lx\t", id, (unsigned long) h); marcos(p); pon("\n"); return h; } }
	return 0;
}
static void ajustes(void) {
	static const char *const n[] = { "opcache.enable", "opcache.enable_cli", "opcache.jit", "opcache.jit_buffer_size", "opcache.memory_consumption", "opcache.interned_strings_buffer", "opcache.max_accelerated_files", "opcache.validate_timestamps", "opcache.revalidate_freq", "pcre.jit", "realpath_cache_size", "memory_limit", "zend.assertions" };
	pon("I\t%s\t1\t%s\t%s\t%ld\tobserver=%d;xdebug=%d;apcu=%d", id, PHP_VERSION, sapi_module.name, periodo_us, ZEND_OBSERVER_ENABLED ? 1 : 0, zend_get_extension("Xdebug") != NULL, zend_hash_str_exists(&module_registry, "apcu", 4));
	for (size_t i = 0; i < sizeof n / sizeof *n; i++) { const char *v = zend_ini_string(n[i], strlen(n[i]), 0); pon(";%s=%s", n[i], v ? v : ""); }
	pon("\n");
}
static void fallo(const char *por) { lleno = true; detecta_para(); char b[160]; snprintf(b, sizeof b, "opmelt: el detector se para en el proceso %d: %s", (int) getpid(), por); php_log_err(b); }
void detecta_vuelca(void) {
	if (!activo) return;
	activo = 0; if (pid_timer != getpid()) return;   /* un hijo de pcntl_fork(): no tiene temporizador y no se apunta (su padre tampoco lo cuenta) */
	uint64_t r = ns(CLOCK_MONOTONIC) - t_reloj, c = ns(CLOCK_THREAD_CPUTIME_ID) - t_cpu; struct stat st; sal.n = 0; sal.mal = false;
	if (fstat(fd, &st)) { fallo(strerror(errno)); return; }
	if (st.st_size < fin_propio) { cabecera = false; for (uint32_t i = 0; i < NFIJA; i++) fija[i].impresa = 0; memset(vista, 0, NVISTA * sizeof *vista); }   /* alguien vacio el archivo: los nombres se escriben otra vez */
	if (!cabecera) { ajustes(); cabecera = true; }
	via[n_via] = 0;
	pon("R\t%s\t%u\t%s\t%d\t%lu\t%lu\t%d\t%d\t%d\t%zu\t%d\n", id, peticion, via, SG(sapi_headers).http_response_code, (unsigned long) (r / 1000), (unsigned long) (c / 1000), (int) muestras, (int) perdidas, (int) tarde, zend_memory_peak_usage(0), (int) sin_nombre);
	for (uint32_t i = 0; i < n_pilas; i++) { pila *p = &pilas[i];
		for (int j = 0; j < p->n; j++) una_funcion(p->f[j]);
		uint64_t h = clave(p);
		pon("P\t%s\t%u\t%c\t%d\t%u\t%u\t%lu\t", id, peticion, p->cat, p->carga, p->linea, p->cuenta, (unsigned long) (p->espera / 1000));
		if (h) pon("=%lx", (unsigned long) h); else marcos(p);
		pon("\n"); }
	peticion++;
	if (sal.mal) { fallo("sin memoria para escribir lo apuntado"); return; }
	if (st.st_size + (off_t) sal.n > limite) { fallo("el archivo llego a opmelt.detecta_mb"); return; }
	/* una sola escritura con O_APPEND: las de varios procesos no se mezclan. Si falla o queda a medias (disco lleno) se para: faltarian nombres para lo siguiente */
	ssize_t w; do w = write(fd, sal.t, sal.n); while (w < 0 && errno == EINTR);
	if (w != (ssize_t) sal.n) { fallo(w < 0 ? strerror(errno) : "escritura incompleta"); return; }
	if (!fstat(fd, &st)) fin_propio = st.st_size;
	tarde = 0;
}
static bool prepara(void) {   /* una vez por proceso: el temporizador no se hereda al crear los hijos */
	pid_timer = getpid(); peticion = 0; cabecera = false; tarde = 0; fin_propio = 0;
	snprintf(id, sizeof id, "%d-%lx", (int) pid_timer, (unsigned long) (ns(CLOCK_REALTIME) / 1000000));
	if (!fija) { fija = calloc(NFIJA, sizeof *fija); pet = calloc(NPET, sizeof *pet); pilas = malloc(NPILA * sizeof *pilas); tabla = calloc(NTPILA, sizeof *tabla); vista = calloc(NVISTA, sizeof *vista); tx_fija.t = malloc(tx_fija.max = 4u << 20); tx_pet.t = malloc(tx_pet.max = 512u << 10); }
	else { memset(fija, 0, NFIJA * sizeof *fija); tx_fija.n = 0; if (vista) memset(vista, 0, NVISTA * sizeof *vista); }
	if (!fija || !pet || !pilas || !tabla || !vista || !tx_fija.t || !tx_pet.t) return false;
	/* una senal de tiempo real que no use nadie, y dirigida a este hilo: otra extension puede tener los suyos */
	struct sigaction sa = {0}, ya; for (num_senal = SIGRTMIN + 8; num_senal < SIGRTMAX; num_senal++) if (!sigaction(num_senal, NULL, &ya) && !(ya.sa_flags & SA_SIGINFO) && ya.sa_handler == SIG_DFL) break;
	if (num_senal >= SIGRTMAX) return false;
	sa.sa_sigaction = senal; sa.sa_flags = SA_SIGINFO | SA_RESTART | SA_ONSTACK; sigemptyset(&sa.sa_mask); if (sigaction(num_senal, &sa, NULL)) return false;
	struct sigevent ev = {0}; ev.sigev_notify = SIGEV_THREAD_ID; ev.sigev_signo = num_senal; ev._sigev_un._tid = (pid_t) syscall(SYS_gettid);
	if (timer_create(CLOCK_THREAD_CPUTIME_ID, &ev, &reloj)) { signal(num_senal, SIG_DFL); return false; }
	hay_reloj = true; struct timespec p = { periodo_us / 1000000, (periodo_us % 1000000) * 1000 }; struct itimerspec it = { p, p }; timer_settime(reloj, 0, &it, NULL);
	return true;
}
void detecta_activa(void) {
	if (fd < 0 || lleno) return;
	if (pid_timer != getpid() && !prepara()) { fallo("no hay temporizador, senal o memoria"); return; }
	if (n_pet) { memset(pet, 0, NPET * sizeof *pet); n_pet = 0; } tx_pet.n = 0;
	if (n_pilas) { memset(tabla, 0, NTPILA * sizeof *tabla); n_pilas = 0; }
	if (bloqueada) { sigset_t b; sigemptyset(&b); sigaddset(&b, num_senal); sigprocmask(SIG_UNBLOCK, &b, NULL); bloqueada = false; }   /* un error fatal corto un mide_quieto() */
	perdidas = 0; muestras = 0; sin_nombre = 0; ocupado = 0; dentro = 0; t_reloj = ns(CLOCK_MONOTONIC); t_cpu = ns(CLOCK_THREAD_CPUTIME_ID); activo = 1;
}
/* Al apagar el modulo (o con el archivo lleno): sin temporizador ni manejador; despues se descarga el .so y una senal tardia saltaria a codigo ya quitado. */
void detecta_para(void) {
	if (hay_reloj && pid_timer == getpid()) timer_delete(reloj);
	if (hay_reloj) signal(num_senal, SIG_IGN);
	hay_reloj = false; activo = 0;
}
bool detecta_encendida(void) { return fd >= 0; }
bool detecta_inicia(int descriptor, const char *us, const char *mb) {
	fd = descriptor; if (fd < 0) return false;
	if (us && atol(us) >= 1000) periodo_us = atol(us);
	if (mb && atol(mb) >= 1) limite = (off_t) atol(mb) << 20;
	return true;
}
