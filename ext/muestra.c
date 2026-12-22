/* Muestreo de CPU por instruccion PHP (solo diagnostico, opmelt.muestrea=<archivo>): para buscar bucles que valga la pena compilar.
   Cada periodo de CPU del proceso (temporizador de CPU con una senal de tiempo real: SIGPROF/ITIMER_PROF ya los usa PHP para max_execution_time)
   se guarda el PC, la instruccion PHP en curso y la pila de marcos PHP; al acabar la peticion (RSHUTDOWN) se vuelca.
   En la VM hibrida de x86-64 con gcc, execute_data va en %r14 y opline en %r15 (zend_execute.c): se leen del contexto de la senal y solo se aceptan si
   coinciden con EG(current_execute_data) y caen dentro de los opcodes de esa funcion; si no, la instruccion de arriba es EX(opline) y la muestra no es «exacta».
   Solo se guardan con nombre las funciones de la cache de OPcache (refcount NULL): sus opcodes y cadenas viven lo que el proceso; las demas cuentan como «no_cache». */
#ifndef _GNU_SOURCE
# define _GNU_SOURCE
#endif
#ifdef HAVE_CONFIG_H
# include "config.h"
#endif
#include "php.h"
#include "SAPI.h"
#include "zend_compile.h"
#include "zend_smart_str.h"
#include "main/php_main.h"
#include <dlfcn.h>
#include <signal.h>
#include <time.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <ucontext.h>
#include <fcntl.h>
#include <unistd.h>
#include "muestra.h"

#define PROF 16
#define MAXM 16384
#define NFUN 16384
#define SENAL (SIGRTMIN + 7)
typedef struct { const zend_op *op; uint32_t last, linea; const zend_string *archivo, *nombre, *clase; bool impresa; } funcion;
typedef struct { int32_t f, i; } marco;                       /* f: indice en fun[], -1 = funcion fuera de la cache de OPcache, -2 = tabla llena */
typedef struct { uintptr_t pc; int32_t guardada; uint8_t clase, t1, t2, exacta, n; marco m[PROF]; } muestra;   /* guardada: EX(opline) del marco de arriba */   /* clase: 0 usuario arriba, 1 funcion interna arriba, 2 sin PHP */
static muestra *buf; static funcion *fun; static volatile sig_atomic_t n_buf, perdidas;
static int fd = -1; static pid_t pid_timer; static long periodo_us = 1000; static timer_t reloj; static bool hay_reloj;
static volatile sig_atomic_t activo, tarde;   /* tarde: muestras entre el fin de una peticion (RSHUTDOWN) y la siguiente: se cuentan para la anterior */
static char uri_ant[512], exe[512]; static unsigned peticion; static void *base_exe; static off_t fin_propio;

static int32_t indice(const zend_op_array *oa, const zend_op *op) {
	if (!oa->opcodes || op < oa->opcodes || op >= oa->opcodes + oa->last) return -1;
	return (int32_t) (op - oa->opcodes);
}
/* Busca o anade la funcion por la direccion de sus opcodes (tabla fija, sin reservar memoria: se llama desde la senal). */
static int32_t func(const zend_op_array *oa) {
	if (oa->refcount) return -1;
	uintptr_t h = ((uintptr_t) oa->opcodes >> 4) * 0x9E3779B97F4A7C15ull;
	for (uint32_t k = 0; k < 64; k++) {
		uint32_t j = (uint32_t) ((h >> 40) + k) % NFUN; funcion *f = &fun[j];
		if (f->op == oa->opcodes) return (int32_t) j;
		if (!f->op) {
			f->op = oa->opcodes; f->last = oa->last; f->linea = oa->line_start; f->archivo = oa->filename; f->nombre = oa->function_name;
			f->clase = oa->scope && (oa->scope->ce_flags & ZEND_ACC_IMMUTABLE) ? oa->scope->name : NULL; f->impresa = false;
			return (int32_t) j;
		}
	}
	return -2;
}
static uint8_t tipo(const zend_execute_data *ex, const zend_op *op, uint8_t clase_op, znode_op n) {
	if (clase_op == IS_UNUSED) return 0;
	const zval *z = clase_op == IS_CONST ? RT_CONSTANT(op, n) : ZEND_CALL_VAR(ex, n.var);
	uint8_t t = Z_TYPE_P(z);
	if (t == IS_REFERENCE) t = 0x80 | Z_TYPE_P(Z_REFVAL_P(z));
	return t;
}
static void senal(int s, siginfo_t *si, void *uc_) {
	(void) s; (void) si;
	if (!activo) { tarde++; return; }
	if (!buf || n_buf >= MAXM) { perdidas++; return; }
	ucontext_t *uc = uc_; muestra *m = &buf[n_buf];
	m->pc = (uintptr_t) uc->uc_mcontext.gregs[REG_RIP]; m->n = 0; m->exacta = 0; m->t1 = m->t2 = 0; m->guardada = -1;
	const zend_execute_data *ex = EG(current_execute_data);
	if (!ex) { m->clase = 2; n_buf++; return; }
	m->clase = ex->func && ZEND_USER_CODE(ex->func->type) ? 0 : 1;
	const zend_execute_data *r14 = (const zend_execute_data *) uc->uc_mcontext.gregs[REG_R14];
	const zend_op *r15 = (const zend_op *) uc->uc_mcontext.gregs[REG_R15];
	int vistos = 0;   /* limite de marcos recorridos (tambien internos): una cadena rota o circular no deja la senal dando vueltas */
	for (const zend_execute_data *e = ex; e && m->n < PROF && vistos++ < 256; e = e->prev_execute_data) {
		if (!e->func || !ZEND_USER_CODE(e->func->type)) continue;
		const zend_op_array *oa = &e->func->op_array; int32_t i = -1;
		if (m->n == 0 && e == ex && e->opline) m->guardada = indice(oa, e->opline);
		if (e == ex && r14 == ex && ((uintptr_t) r15 - (uintptr_t) oa->opcodes) % sizeof(zend_op) == 0 && (i = indice(oa, r15)) >= 0) {
			m->exacta = 1; m->t1 = tipo(e, r15, r15->op1_type, r15->op1); m->t2 = tipo(e, r15, r15->op2_type, r15->op2);
		} else i = e->opline ? indice(oa, e->opline) : -1;
		m->m[m->n].f = func(oa); m->m[m->n].i = i; m->n++;
	}
	n_buf++;
}

static void nombre(smart_str *s, int32_t k) {
	if (k < 0) { smart_str_appends(s, k == -1 ? "no_cache" : "tabla_llena"); return; }
	const funcion *f = &fun[k];
	smart_str_append_printf(s, "%s:%u:%s%s%s", f->archivo ? ZSTR_VAL(f->archivo) : "?", f->linea,
		f->clase ? ZSTR_VAL(f->clase) : "", f->clase ? "::" : "", f->nombre ? ZSTR_VAL(f->nombre) : "{main}");
}
/* Bucles de una funcion, una vez por proceso: cada salto hacia atras [destino, salto]. */
static void bucles(smart_str *s, int32_t k) {
	if (k < 0 || fun[k].impresa) return;
	funcion *f = &fun[k]; f->impresa = true;
	smart_str_appends(s, "B\t"); nombre(s, k); smart_str_appendc(s, '\t');
	for (uint32_t i = 0; i < f->last; i++) {
		const zend_op *op = &f->op[i]; const zend_op *d = NULL;
		switch (op->opcode) {
			case ZEND_JMP: d = OP_JMP_ADDR(op, op->op1); break;
			case ZEND_JMPZ: case ZEND_JMPNZ: case ZEND_JMPZ_EX: case ZEND_JMPNZ_EX: case ZEND_JMP_SET: case ZEND_COALESCE: case ZEND_JMP_NULL:
			case ZEND_FE_RESET_R: case ZEND_FE_RESET_RW: case ZEND_FE_FETCH_R: case ZEND_FE_FETCH_RW: d = OP_JMP_ADDR(op, op->op2); break;
		}
		if (d >= f->op && d < f->op + f->last && d <= op) smart_str_append_printf(s, "%u-%u,", (uint32_t) (d - f->op), i);
	}
	smart_str_appendc(s, '\n');
}
void muestra_vuelca(void) {
	activo = 0;
	if (fd < 0 || !buf) return;
	struct stat st;   /* si alguien vacio el archivo, las tablas de bucles ya escritas se perdieron: se escriben de nuevo */
	if (!fstat(fd, &st) && st.st_size < fin_propio) for (int k = 0; k < NFUN; k++) fun[k].impresa = false;
	sigset_t b, v; sigemptyset(&b); sigaddset(&b, SENAL); sigprocmask(SIG_BLOCK, &b, &v);
	smart_str s = {0}; char *ru = sapi_getenv("REQUEST_URI", sizeof "REQUEST_URI" - 1);   /* detras de un controlador frontal request_uri es siempre /index.php */
	const char *uri0 = ru && *ru ? ru : SG(request_info).request_uri ? SG(request_info).request_uri : "-";
	char *pu = sapi_getenv("SERVER_PORT", sizeof "SERVER_PORT" - 1); char uri[600];   /* dos sitios pueden pedir la misma ruta en puertos distintos */
	snprintf(uri, sizeof uri, "%s%s%s", pu && *pu ? pu : "", pu && *pu ? " " : "", uri0); if (pu) efree(pu);
	if (tarde && uri_ant[0]) smart_str_append_printf(&s, "T\t%s\t%d\n", uri_ant, (int) tarde);
	tarde = 0; snprintf(uri_ant, sizeof uri_ant, "%s", uri);
	for (int k = 0; k < n_buf; k++) {
		const muestra *m = &buf[k]; Dl_info d; const char *obj = "?"; uintptr_t off = m->pc;   /* el PC se resuelve fuera de linea con la tabla de simbolos completa */
		if (dladdr((void *) m->pc, &d)) { obj = d.dli_fbase == base_exe || !d.dli_fname || !*d.dli_fname ? exe : d.dli_fname; off = m->pc - (uintptr_t) d.dli_fbase; }   /* FPM cambia argv[0] */
		for (int j = 0; j < m->n; j++) bucles(&s, m->m[j].f);
		smart_str_append_printf(&s, "M\t%s\t%d.%u\t%u\t%s\t%lx\t%u\t%u\t%u\t", uri, (int) getpid(), peticion, m->clase, obj, (unsigned long) off, m->exacta, m->t1, m->t2);
		for (int j = 0; j < m->n; j++) { if (j) smart_str_appendc(&s, '|'); nombre(&s, m->m[j].f); smart_str_append_printf(&s, "@%d", m->m[j].i); }
		smart_str_append_printf(&s, "\t%d\n", m->guardada);
	}
	if (perdidas) smart_str_append_printf(&s, "P\t%s\t%d\n", uri, (int) perdidas);
	n_buf = 0; perdidas = 0; peticion++;
	sigprocmask(SIG_SETMASK, &v, NULL);
	if (ru) efree(ru);
	if (s.s) { flock(fd, LOCK_EX); if (write(fd, ZSTR_VAL(s.s), ZSTR_LEN(s.s)) < 0) {} if (!fstat(fd, &st)) fin_propio = st.st_size; flock(fd, LOCK_UN); smart_str_free(&s); }
}
/* En cada peticion: el temporizador se arma una vez por proceso (no se hereda al crear el proceso hijo). */
void muestra_activa(void) {
	if (fd < 0) return;
	if (pid_timer == getpid()) { activo = 1; return; }
	pid_timer = getpid(); n_buf = 0; perdidas = 0; tarde = 0; uri_ant[0] = 0; peticion = 0;
	ssize_t l = readlink("/proc/self/exe", exe, sizeof exe - 1); exe[l > 0 ? l : 0] = 0;
	Dl_info d0; base_exe = dladdr((void *) php_version, &d0) ? d0.dli_fbase : NULL;
	if (!buf) buf = calloc(MAXM, sizeof *buf);
	if (!fun) fun = calloc(NFUN, sizeof *fun); else memset(fun, 0, NFUN * sizeof *fun);
	if (!buf || !fun) return;
	struct sigaction sa = {0}; sa.sa_sigaction = senal; sa.sa_flags = SA_SIGINFO | SA_RESTART; sigemptyset(&sa.sa_mask); sigaction(SENAL, &sa, NULL);
	struct sigevent ev = {0}; ev.sigev_notify = SIGEV_SIGNAL; ev.sigev_signo = SENAL;
	if (timer_create(CLOCK_PROCESS_CPUTIME_ID, &ev, &reloj)) return;
	hay_reloj = true; activo = 1;
	struct itimerspec it = { { periodo_us / 1000000, (periodo_us % 1000000) * 1000 }, { periodo_us / 1000000, (periodo_us % 1000000) * 1000 } };
	timer_settime(reloj, 0, &it, NULL);
}
/* Al apagar el modulo: sin temporizador ni manejador (despues se descarga el .so y una senal tardia saltaria a codigo ya quitado). */
void muestra_para(void) {
	if (hay_reloj && pid_timer == getpid()) timer_delete(reloj);
	hay_reloj = false; activo = 0; signal(SENAL, SIG_IGN);
}
int muestra_encendida(void) { return fd >= 0; }
int muestra_inicia(const char *ruta, const char *us) {
	if (!ruta || !*ruta) return 0;
	if (us && atol(us) >= 100) periodo_us = atol(us);
	fd = open(ruta, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK, 0600); struct stat st;   /* una FIFO sin lector no bloquea */
	/* como los demas registros: un archivo normal, de este usuario y sin permisos para nadie mas */
	if (fd >= 0 && (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_uid != geteuid() || (st.st_mode & 077))) { close(fd); fd = -1; }
	if (fd >= 0) fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) & ~O_NONBLOCK);
	return fd >= 0;
}
