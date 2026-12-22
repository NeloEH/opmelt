/* nativo: enlaza las funciones PHP guardadas por opcache con su version recompilada. */
#ifndef _GNU_SOURCE
# define _GNU_SOURCE
#endif
#ifdef HAVE_CONFIG_H
# include "config.h"
#endif
#include "php.h"
#include "php_ini.h"
#include "SAPI.h"
#include "zend_extensions.h"
#include "zend_vm.h"
#include "zend_observer.h"
#include "zend_smart_str.h"
#include "ext/standard/info.h"
#include <dlfcn.h>
#include <link.h>
#include <sys/mman.h>
#include <sys/file.h>
#include <sys/resource.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include "nativo.h"
#include <sys/random.h>
#include <sys/stat.h>
#include <x86intrin.h>

typedef struct { uint64_t enlazadas, sin_version, op_enlazados, op_sin, sin_enlazar; } nativo_marcador;
static nativo_marcador *marcador, marcador_local;
static bool marcador_justo, activa_justa, sin_activa, no_enlaza;
static const nativo_lib *lib;
static struct stat lib_st; static char lib_ruta[PATH_MAX]; /* identidad de la biblioteca cargada: ruta, fecha y tamano */
static const char *motivo; /* por que esta apagado; se ve en nativo_info() */
static int fd_volcado = -1, fd_falta = -1;
static char *ini_lib, *ini_graba, *ini_falta;

/* --- huella de 128 bits --- */
typedef struct { uint64_t a, b; } huella;
static inline uint64_t rot(uint64_t x, int r) { return (x << r) | (x >> (64 - r)); }
static inline void h_u64(huella *h, uint64_t v) {
	h->a = rot((h->a ^ v) * 0x9E3779B185EBCA87ull, 31) * 0xC2B2AE3D27D4EB4Full + 0x165667B19E3779F9ull;
	h->b = rot((h->b + v) * 0xFF51AFD7ED558CCDull, 29) ^ (h->a * 0xC4CEB9FE1A85EC53ull);
}
static void h_mem(huella *h, const char *p, size_t n) {
	h_u64(h, n);
	while (n >= 8) { uint64_t v; memcpy(&v, p, 8); h_u64(h, v); p += 8; n -= 8; }
	if (n) { uint64_t v = 0; memcpy(&v, p, n); h_u64(h, v); }
}
/* Las claves internas de clases y funciones acaban en $<contador>, que cambia en cada proceso. */
static size_t largo_estable(const char *p, size_t n) {
	if (n && p[0] == 0) for (size_t i = n; i-- > 1;) { if (p[i] == '$') return i; if (!isxdigit((unsigned char) p[i])) break; }
	return n;
}

static void h_zval(huella *h, const zval *z, int prof) {
	h_u64(h, Z_TYPE_P(z));
	switch (Z_TYPE_P(z)) {
		case IS_LONG: case IS_DOUBLE: h_u64(h, (uint64_t) Z_LVAL_P(z)); break;
		case IS_STRING: h_mem(h, Z_STRVAL_P(z), largo_estable(Z_STRVAL_P(z), Z_STRLEN_P(z))); break;
		case IS_ARRAY: {
			zend_ulong i; zend_string *k; zval *v;
			h_u64(h, zend_hash_num_elements(Z_ARRVAL_P(z)));
			if (prof > 64) break;
			ZEND_HASH_FOREACH_KEY_VAL(Z_ARRVAL_P(z), i, k, v) {
				if (k) h_mem(h, ZSTR_VAL(k), ZSTR_LEN(k)); else h_u64(h, i);
				h_zval(h, v, prof + 1);
			} ZEND_HASH_FOREACH_END();
			break;
		}
		default: break;
	}
}
static uint32_t indice_manejador(const zend_op *op) {
	zend_op c = *op;
	zend_serialize_opcode_handler(&c);
	return (uint32_t)(uintptr_t) c.handler;
}
static bool ya_enlazado(const zend_op_array *oa);
/* Un operando sin tipo puede traer basura si su opcode no lo lee: no debe entrar en la huella. */
static bool usado(const zend_op *o, int cual) {
	if ((cual == 1 ? o->op1_type : o->op2_type) != IS_UNUSED) return true;
	if (cual == 2 && o->opcode == ZEND_RECV) return true; /* mascara de tipos admitidos: Zend la lee aunque no la declare */
	uint32_t f = zend_get_opcode_flags(o->opcode), m = (cual == 1 ? ZEND_VM_OP1_FLAGS(f) : ZEND_VM_OP2_FLAGS(f)) & ZEND_VM_OP_MASK;
	return m == ZEND_VM_OP_NUM || m == ZEND_VM_OP_JMP_ADDR || m == ZEND_VM_OP_TRY_CATCH || m == ZEND_VM_OP_CLASS_FETCH || m == ZEND_VM_OP_CONST_FETCH || m == ZEND_VM_OP_CACHE_SLOT;
}
static huella calcula(const zend_op_array *oa) {
	huella h = { 0x243F6A8885A308D3ull, 0x13198A2E03707344ull };
	h_u64(&h, NATIVO_ABI); h_u64(&h, PHP_VERSION_ID);
	h_u64(&h, ((uint64_t) oa->last << 32) | oa->last_literal);
	h_u64(&h, ((uint64_t) oa->last_var << 32) | oa->T);
	h_u64(&h, ((uint64_t) oa->num_args << 32) | oa->required_num_args);
	h_u64(&h, oa->fn_flags & (ZEND_ACC_GENERATOR | ZEND_ACC_VARIADIC | ZEND_ACC_HAS_TYPE_HINTS | ZEND_ACC_HAS_RETURN_TYPE | ZEND_ACC_RETURN_REFERENCE | ZEND_ACC_STRICT_TYPES | ZEND_ACC_HAS_FINALLY_BLOCK | ZEND_ACC_STATIC));
	for (uint32_t i = 0; i < oa->last; i++) {
		const zend_op *o = &oa->opcodes[i];
		h_u64(&h, ((uint64_t) (usado(o, 1) ? o->op1.var : 0) << 32) | (usado(o, 2) ? o->op2.var : 0));
		h_u64(&h, ((uint64_t) o->result.var << 32) | o->extended_value);
		h_u64(&h, ((uint64_t) indice_manejador(o) << 32) | ((uint32_t) o->opcode << 24) | (o->op1_type << 16) | (o->op2_type << 8) | o->result_type);
	}
	for (int i = 0; i < oa->last_literal; i++) h_zval(&h, &oa->literals[i], 0);
	for (int i = 0; i < oa->last_try_catch; i++) {
		h_u64(&h, ((uint64_t) oa->try_catch_array[i].try_op << 32) | oa->try_catch_array[i].catch_op);
		h_u64(&h, ((uint64_t) oa->try_catch_array[i].finally_op << 32) | oa->try_catch_array[i].finally_end);
	}
	for (int i = 0; i < oa->last_live_range; i++) {
		h_u64(&h, ((uint64_t) oa->live_range[i].var << 32) | oa->live_range[i].start); h_u64(&h, oa->live_range[i].end);
	}
	return h;
}

/* --- grabacion --- */
static void esc(smart_str *s, const char *p, size_t n) {
	static const char hx[] = "0123456789abcdef";
	for (size_t i = 0; i < n; i++) {
		unsigned char c = p[i];
		if (c > 32 && c < 127 && c != '%') smart_str_appendc(s, c);
		else { smart_str_appendc(s, '%'); smart_str_appendc(s, hx[c >> 4]); smart_str_appendc(s, hx[c & 15]); }
	}
}
static int op_indice(const zend_op_array *oa, const zend_op *o, const znode_op *n, uint8_t t) {
	if (t == IS_CONST) return (int) (RT_CONSTANT(o, *n) - oa->literals);
	if (t == IS_UNUSED) return (int) n->num;
	return (int) n->var;
}
static void graba(const zend_op_array *oa, huella h) {
	smart_str s = {0};
	smart_str_append_printf(&s, "F %016lx %016lx %u %d %u %u %u %u ", h.a, h.b, oa->last, oa->last_var, oa->T, oa->num_args, oa->required_num_args, oa->fn_flags);
	if (oa->scope && oa->scope->name) { esc(&s, ZSTR_VAL(oa->scope->name), ZSTR_LEN(oa->scope->name)); smart_str_appends(&s, "::"); }
	if (oa->function_name) esc(&s, ZSTR_VAL(oa->function_name), ZSTR_LEN(oa->function_name)); else smart_str_appends(&s, "{archivo}");
	smart_str_appendc(&s, ' ');
	if (oa->filename) esc(&s, ZSTR_VAL(oa->filename), ZSTR_LEN(oa->filename));
	smart_str_append_printf(&s, ":%u\n", oa->line_start);
	for (int i = 0; i < oa->last_literal; i++) {
		const zval *z = &oa->literals[i];
		switch (Z_TYPE_P(z)) {
			case IS_LONG: smart_str_append_printf(&s, "L i " ZEND_LONG_FMT "\n", Z_LVAL_P(z)); break;
			case IS_DOUBLE: smart_str_append_printf(&s, "L d %016lx\n", (uint64_t) Z_LVAL_P(z)); break;
			case IS_STRING: smart_str_appends(&s, "L s "); esc(&s, Z_STRVAL_P(z), Z_STRLEN_P(z)); smart_str_appendc(&s, '\n'); break;
			case IS_ARRAY: {
				zval *v; smart_str_appends(&s, "L a");
				/* solo hace falta para las tablas de saltos */
				ZEND_HASH_FOREACH_VAL(Z_ARRVAL_P(z), v) { if (Z_TYPE_P(v) == IS_LONG) smart_str_append_printf(&s, " " ZEND_LONG_FMT, Z_LVAL_P(v)); else break; } ZEND_HASH_FOREACH_END();
				smart_str_appendc(&s, '\n'); break;
			}
			default: smart_str_append_printf(&s, "L %d\n", Z_TYPE_P(z));
		}
	}
	for (uint32_t i = 0; i < oa->last; i++) {
		const zend_op *o = &oa->opcodes[i];
		const bool u1 = usado(o, 1), u2 = usado(o, 2);
		/* opcode manejador t1 t2 tr op1 op2 res ext crudo1 crudo2 */
		smart_str_append_printf(&s, "O %u %u %u %u %u %d %d %u %u %d %d\n", o->opcode, indice_manejador(o), o->op1_type, o->op2_type, o->result_type,
			/* lo que no entra en la huella se graba a cero, para que el generador no pueda depender de ello */
			u1 ? op_indice(oa, o, &o->op1, o->op1_type) : 0, u2 ? op_indice(oa, o, &o->op2, o->op2_type) : 0, o->result.var, o->extended_value, u1 ? (int) o->op1.num : 0, u2 ? (int) o->op2.num : 0);
	}
	for (int i = 0; i < oa->last_try_catch; i++)
		smart_str_append_printf(&s, "T %u %u %u %u\n", oa->try_catch_array[i].try_op, oa->try_catch_array[i].catch_op, oa->try_catch_array[i].finally_op, oa->try_catch_array[i].finally_end);
	smart_str_appends(&s, "E\n"); smart_str_0(&s);
	flock(fd_volcado, LOCK_EX);
	if (write(fd_volcado, ZSTR_VAL(s.s), ZSTR_LEN(s.s)) < 0) { /* disco lleno: se nota al generar */ }
	flock(fd_volcado, LOCK_UN);
	smart_str_free(&s);
}

/* --- enlace --- */
static const nativo_fn *busca(huella h) {
	int64_t lo = 0, hi = (int64_t) lib->n_fn - 1;
	while (lo <= hi) {
		int64_t m = (lo + hi) / 2; const nativo_fn *f = &lib->fn[m];
		if (f->h1 == h.a && f->h2 == h.b) return f;
		if (f->h1 < h.a || (f->h1 == h.a && f->h2 < h.b)) lo = m + 1; else hi = m - 1;
	}
	return NULL;
}
static void *puertas_ini, *puertas_fin;
static bool es_puerta(const void *p) { return lib && p >= puertas_ini && p < puertas_fin; }
static bool ya_enlazado(const zend_op_array *oa) {
	for (uint32_t i = 0; i < oa->last; i++) if (es_puerta(oa->opcodes[i].handler)) return true;
	return false;
}
/* La memoria de opcache son decenas de MB en paginas de 4 KB: leerla agota la tabla de traduccion del procesador. Se pasa a paginas de 2 MB
   segun se llena. MADV_COLLAPSE (Linux 6.1) no necesita cambiar la configuracion del sistema; si el nucleo no lo admite, todo sigue igual. */
#ifndef MADV_COLLAPSE
# define MADV_COLLAPSE 25
#endif
#define GRANDE (2ul << 20)
static bool sin_grandes;
/* Apagadas por defecto: en las pruebas subian unos 8-9 MB de PSS sin un ahorro de CPU estable. NATIVO_TEXTO=2m pasa el codigo de PHP y de la biblioteca a
   paginas de 2 MB; NATIVO_OPCACHE=2m reserva un hueco alineado y pasa ahi la memoria de opcache, y =alineada solo reserva el hueco. NATIVO_PAGINAS=2m enciende
   las dos si no se dice otra cosa; NATIVO_PAGINAS=4k las apaga y manda sobre ambas. */
static bool texto_grande, oc_alinea, oc_colapsa;
static size_t compartida_en_grandes, fallos_colapso;
static bool texto_fallo, prohibe_texto; static char pedido[64];
static void agranda_compartida(const void *p) {
	static uintptr_t ini, fin, hecho;
	if (!oc_colapsa || (hecho && (uintptr_t) p < hecho && (uintptr_t) p >= ini)) return;
	if (!hecho || (uintptr_t) p < ini || (uintptr_t) p >= fin) {
		FILE *f = fopen("/proc/self/maps", "r"); char l[512]; ini = fin = 0; if (!f) { oc_colapsa = false; return; }
		while (fgets(l, sizeof l, f)) { unsigned long a, b; char per[5]; if (sscanf(l, "%lx-%lx %4s", &a, &b, per) == 3 && (uintptr_t) p >= a && (uintptr_t) p < b) { if (per[3] == 's') { ini = (a + GRANDE - 1) & ~(GRANDE - 1); fin = b & ~(GRANDE - 1); } break; } }
		fclose(f); hecho = ini; if (fin <= ini) { oc_colapsa = false; return; }
	}
	/* Solo bloques ya llenos, y pocos por llamada: se hace con el bloqueo de opcache tomado. */
	static int fallos;
	for (int i = 0; i < 4 && hecho < fin && hecho + GRANDE <= (uintptr_t) p; i++) {
		if (!madvise((void *) hecho, GRANDE, MADV_COLLAPSE)) compartida_en_grandes += GRANDE;
		else { fallos_colapso++; if ((errno == ENOMEM || errno == EAGAIN || errno == EBUSY) && ++fallos < 32) return; } /* falta de memoria pasajera: se reintenta en la siguiente */
		hecho += GRANDE; /* hecha; o vacia o nucleo antiguo, y se queda en paginas de 4 KB */
	}
}
/* Las paginas grandes exigen una direccion multiplo de 2 MB, y opcache acepta la que le den entre 1 y 2 GB. Mientras arranca se ocupa todo ese tramo salvo un hueco alineado, para que caiga ahi.
   El hueco va en una posicion al azar en cada arranque, para no dejar la memoria de opcache siempre en la misma direccion (ASLR). */
#ifndef MAP_FIXED_NOREPLACE
# define MAP_FIXED_NOREPLACE 0x100000
#endif
static struct { char *p; size_t n; } tapon[2];
static void destapa(void) { for (int i = 0; i < 2; i++) if (tapon[i].p) { munmap(tapon[i].p, tapon[i].n); tapon[i].p = NULL; } }
static void tapa(void) {
	const uintptr_t ini = 0x40000000ul, fin = 0x80000000ul, desde = ini + 0x4000000ul; /* el nucleo empieza a buscar hasta 32 MB despues de «ini» */
	uintptr_t hueco;
	zend_long mb = 128; if (cfg_get_long("opcache.memory_consumption", &mb) == FAILURE) mb = 128; /* opcache aun no ha registrado sus opciones */
	size_t n = mb >= 8 && mb < 4096 ? (size_t) mb << 20 : 0;
	struct rlimit l; if (getrlimit(RLIMIT_AS, &l) || l.rlim_cur != RLIM_INFINITY) return; /* el tramo cuenta como memoria virtual: con limite no se arriesga */
	if (!oc_alinea || !n || n % GRANDE || desde + n + GRANDE >= fin) return;
	uint64_t r; if (getrandom(&r, sizeof r, GRND_NONBLOCK) != sizeof r) return; /* sin azar no se fija una direccion: opcache elige la suya */
	hueco = desde + r % ((fin - desde - n - GRANDE) / GRANDE) * GRANDE;
	const uintptr_t a[2] = { ini, hueco + n + GRANDE }, b[2] = { hueco, fin };
	for (int i = 0; i < 2; i++) {
		void *q = mmap((void *) a[i], b[i] - a[i], PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE, -1, 0);
		if (q == MAP_FAILED) { destapa(); return; }
		tapon[i].p = q; tapon[i].n = b[i] - a[i];
		if (q != (void *) a[i]) { destapa(); return; }
	}
}
static size_t nativo_persiste(zend_op_array *oa, void *mem) {
	if (oa->opcodes) agranda_compartida(oa->opcodes);
	if (!oa->opcodes || !oa->last || (fd_volcado < 0 && !lib)) return 0;
	if (ya_enlazado(oa)) return 0;
	huella h = calcula(oa);
	if (fd_volcado >= 0) graba(oa, h);
	if (lib) {
		const nativo_fn *f = busca(h);
		if (f && no_enlaza) __atomic_add_fetch(&marcador->sin_enlazar, 1, __ATOMIC_RELAXED);   /* NATIVO_ENLAZA=no: se busca y se encuentra, pero sigue Zend */
		else if (f) {
			for (uint32_t i = 0; i < f->n; i++) ((zend_op *) oa->opcodes)[f->entradas[i]].handler = f->puertas[i];
			__atomic_add_fetch(&marcador->enlazadas, 1, __ATOMIC_RELAXED); __atomic_add_fetch(&marcador->op_enlazados, oa->last, __ATOMIC_RELAXED);
		} else {
			__atomic_add_fetch(&marcador->sin_version, 1, __ATOMIC_RELAXED); __atomic_add_fetch(&marcador->op_sin, oa->last, __ATOMIC_RELAXED);
			if (fd_falta >= 0) { char b[1024]; int n = snprintf(b, sizeof b, "%s::%s %s:%u\n", oa->scope && oa->scope->name ? ZSTR_VAL(oa->scope->name) : "", oa->function_name ? ZSTR_VAL(oa->function_name) : "", oa->filename ? ZSTR_VAL(oa->filename) : "", oa->line_start); if (write(fd_falta, b, MIN(n, (int) sizeof b)) < 0) {} }
		}
	}
	return 0;
}

/* El JIT y la cache en disco de opcache tambien tocan los manejadores: con ellos no se enlaza nada. */
static const char *incompatible(void) {
	const char *j = zend_ini_string("opcache.jit", sizeof("opcache.jit") - 1, 0), *c = zend_ini_string("opcache.file_cache", sizeof("opcache.file_cache") - 1, 0);
	if (c && *c) return "opcache.file_cache";
	if (j && *j && strcasecmp(j, "disable") && /* «off» no basta: un programa podria encenderlo despues */ zend_ini_long("opcache.jit_buffer_size", sizeof("opcache.jit_buffer_size") - 1, 0)) return "opcache.jit";
	return NULL;
}
/* Pasa el codigo a paginas de 2 MB: con decenas de MB, las de 4 KB agotan la tabla de traduccion del procesador. */
static size_t en_grandes;
/* Lo remapeado, para luego leer en smaps cuanto esta de verdad en 2 MB: MADV_HUGEPAGE es solo una indicacion al nucleo. */
static struct { uintptr_t a, b; bool lib; } trozos[16]; static int n_trozos; static bool remapea_lib;
static int a_grandes(struct dl_phdr_info *i, size_t n, void *d) {
	if (i->dlpi_addr != (ElfW(Addr)) d) return 0;
	for (int k = 0; k < i->dlpi_phnum; k++) {
		const ElfW(Phdr) *p = &i->dlpi_phdr[k];
		if (p->p_type != PT_LOAD || !(p->p_flags & PF_X)) continue;
		uintptr_t a = (i->dlpi_addr + p->p_vaddr + GRANDE - 1) & ~(GRANDE - 1), b = (i->dlpi_addr + p->p_vaddr + p->p_memsz) & ~(GRANDE - 1);
		if (b <= a) continue;
		char *m = mmap(NULL, b - a + GRANDE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		if (m == MAP_FAILED) { texto_fallo = true; return 1; }
		char *c = (char *) (((uintptr_t) m + GRANDE - 1) & ~(GRANDE - 1));
		if (c > m) munmap(m, c - m);
		if (c < m + GRANDE) munmap(c + (b - a), m + GRANDE - c);
		if (madvise(c, b - a, MADV_HUGEPAGE)) { munmap(c, b - a); texto_fallo = true; return 1; }
		memcpy(c, (void *) a, b - a);
		if (mprotect(c, b - a, PROT_READ | PROT_EXEC) || mremap(c, b - a, b - a, MREMAP_MAYMOVE | MREMAP_FIXED, (void *) a) == MAP_FAILED) { munmap(c, b - a); texto_fallo = true; return 1; }
		en_grandes += b - a; if (n_trozos < 16) { trozos[n_trozos].a = a; trozos[n_trozos].b = b; trozos[n_trozos++].lib = remapea_lib; }
	}
	return 1;
}
/* El primer objeto de la lista es el propio ejecutable de PHP. Se hace antes de crear los procesos hijos, que lo comparten. */
static int primero_a_grandes(struct dl_phdr_info *i, size_t n, void *d) { a_grandes(i, n, (void *) i->dlpi_addr); return 1; }
static void carga(const char *ruta) {
	const char *no = incompatible();
	if (no) { motivo = no; return; }
	void *d = dlopen(ruta, RTLD_NOW | RTLD_GLOBAL);
	if (!d) { zend_error(E_CORE_WARNING, "nativo: %s", dlerror()); return; }
	if (stat(ruta, &lib_st)) memset(&lib_st, 0, sizeof lib_st);
	snprintf(lib_ruta, sizeof lib_ruta, "%s", ruta);
	nativo_lib *l = dlsym(d, "nativo_biblioteca");
	if (!l || l->abi != NATIVO_ABI || strcmp(l->php, PHP_VERSION)) { zend_error(E_CORE_WARNING, "nativo: biblioteca de otra version (%s)", l ? l->php : "?"); return; }
	if (ZEND_OBSERVER_ENABLED) { motivo = "observador activo"; return; }
	for (uint32_t i = 0; i < l->n_man; i++) {
		zend_op o; memset(&o, 0, sizeof o);
		o.handler = (const void *)(uintptr_t) l->man_idx[i];
		zend_deserialize_opcode_handler(&o);
		l->man[i] = (void *) zend_get_opcode_handler_func(&o);
	}
	void **lim = dlsym(d, "nativo_limites"); puertas_ini = lim[0]; puertas_fin = lim[1];
	if (texto_grande) { struct link_map *lm; remapea_lib = true; if (!dlinfo(d, RTLD_DI_LINKMAP, &lm)) dl_iterate_phdr(a_grandes, (void *) lm->l_addr); remapea_lib = false; }
	lib = l;
}

/* Solo para medir, con NATIVO_CUENTA_INTERNADO=1: unserialize() busca cada clave de array u objeto entre las cadenas internadas de opcache (calcula su hash y la
   busca en la tabla compartida). Se envuelve ese manejador para contar llamadas, bytes, longitudes, cuantas se encuentran y sus ciclos, y para simular cachés
   pequenas que devolverian la misma cadena internada sin calcular el hash: de 64, 256 y 1024 huecos, que duran todo el proceso o se vacian en cada peticion.
   La de todo el proceso solo guarda cadenas permanentes (las de peticion se liberan al acabarla); tras un reinicio de opcache su cuenta puede no ser exacta. */
#define N_CACHE 3
static const unsigned tam_cache[N_CACHE] = { 64, 256, 1024 };
static struct { uint64_t llamadas, bytes, encontradas, ciclos, ciclos_encontradas, ciclos_busqueda, largo[6], acierto[2][N_CACHE], ciclos_acierto[2][N_CACHE]; } ci;
static zend_string *cache_sim[2][N_CACHE][1024];
static zend_string_init_existing_interned_func_t intern_orig;
static bool cuenta_internado;
static inline unsigned clave_cache(const char *s, size_t n) {
	uint64_t a = 0, b = 0; memcpy(&a, s, MIN(n, 8)); if (n > 8) memcpy(&b, s + n - 8, 8);
	uint64_t h = (a ^ rot(b, 29) ^ n) * 0x9E3779B97F4A7C15ull; return (unsigned)(h >> 40);
}
static zend_string *ZEND_FASTCALL intern_contado(const char *s, size_t n, bool permanent) {
	/* lo que costaria mirar la cache de verdad (1024 huecos, por peticion), con el mismo reloj que la llamada original */
	uint64_t t0 = __rdtsc(); zend_string *q = cache_sim[1][2][clave_cache(s, n) & 1023]; volatile bool ok = q && ZSTR_LEN(q) == n && !memcmp(ZSTR_VAL(q), s, n); (void) ok;
	ci.ciclos_busqueda += __rdtsc() - t0;
	t0 = __rdtsc(); zend_string *r = intern_orig(s, n, permanent); uint64_t c = __rdtsc() - t0;
	ci.llamadas++; ci.bytes += n; ci.ciclos += c; ci.largo[n <= 4 ? 0 : n <= 8 ? 1 : n <= 16 ? 2 : n <= 32 ? 3 : n <= 64 ? 4 : 5]++;
	if (!r || !ZSTR_IS_INTERNED(r)) return r;   /* una cadena nueva no se puede guardar: es de esta llamada */
	ci.encontradas++; ci.ciclos_encontradas += c; unsigned k = clave_cache(s, n);
	for (int v = 0; v < 2; v++) for (int i = 0; i < N_CACHE; i++) {
		zend_string **h = &cache_sim[v][i][k & (tam_cache[i] - 1)];
		if (*h && ZSTR_LEN(*h) == n && !memcmp(ZSTR_VAL(*h), s, n)) { ci.acierto[v][i]++; ci.ciclos_acierto[v][i] += c; }
		else if (v == 1 || (GC_FLAGS(r) & IS_STR_PERMANENT)) *h = r;   /* la de todo el proceso solo guarda las que duran mas que la peticion */
	}
	return r;
}
static void engancha_internado(void) {
	if (!cuenta_internado) return;
	memset(cache_sim[1], 0, sizeof cache_sim[1]);   /* la cache simulada «por peticion» */
	if (zend_string_init_existing_interned == intern_contado) return;
	intern_orig = zend_string_init_existing_interned;
	zend_interned_strings_set_request_storage_handlers(zend_new_interned_string, zend_string_init_interned, intern_contado);
	zend_string_init_existing_interned = intern_contado;
}
static void da_internado(zval *z) {
	array_init(z); add_assoc_long(z, "llamadas", ci.llamadas); add_assoc_long(z, "bytes", ci.bytes); add_assoc_long(z, "encontradas", ci.encontradas);
	add_assoc_long(z, "ciclos", ci.ciclos); add_assoc_long(z, "ciclos_encontradas", ci.ciclos_encontradas); add_assoc_long(z, "ciclos_busqueda", ci.ciclos_busqueda);
	zval l; array_init(&l); static const char *const nl[6] = { "1-4", "5-8", "9-16", "17-32", "33-64", "65+" }; for (int i = 0; i < 6; i++) add_assoc_long(&l, nl[i], ci.largo[i]); add_assoc_zval(z, "largo", &l);
	static const char *const nv[2] = { "proceso", "peticion" };
	for (int v = 0; v < 2; v++) { zval a; array_init(&a); for (int i = 0; i < N_CACHE; i++) { zval e; array_init(&e); add_assoc_long(&e, "aciertos", ci.acierto[v][i]); add_assoc_long(&e, "ciclos", ci.ciclos_acierto[v][i]); add_index_zval(&a, tam_cache[i], &e); } add_assoc_zval(z, nv[v], &a); }
}
PHP_FUNCTION(nativo_info) {
	ZEND_PARSE_PARAMETERS_NONE();
	array_init(return_value);
	add_assoc_bool(return_value, "activo", lib != NULL);
	if (motivo) add_assoc_string(return_value, "apagado_por", motivo);
	add_assoc_long(return_value, "funciones_en_biblioteca", lib ? lib->n_fn : 0);
	if (lib) { add_assoc_string(return_value, "biblioteca", lib_ruta); add_assoc_long(return_value, "biblioteca_fecha", lib_st.st_mtime); add_assoc_long(return_value, "biblioteca_bytes", lib_st.st_size); }
	add_assoc_long(return_value, "bytes_en_paginas_grandes", en_grandes);
	add_assoc_long(return_value, "bytes_compartidos_en_paginas_grandes", compartida_en_grandes);
	/* Lo pedido (las variables, tal cual) y lo que de verdad hay en este proceso segun /proc/self/smaps: el codigo remapeado de PHP y de la biblioteca en 2 MB
	   (AnonHugePages) y opcache, el unico mapeo compartido de opcache.memory_consumption: alineado o no, y cuanto esta en 2 MB (ShmemPmdMapped). */
	size_t t_php = 0, t_lib = 0, oc_2m = 0; int n_oc = 0; bool oc_al = false, leido = false;
	size_t oc_n = (size_t) zend_ini_long("opcache.memory_consumption", sizeof("opcache.memory_consumption") - 1, 0) << 20;
	FILE *f = fopen("/proc/self/smaps", "r");
	if (f) { char l[256]; int t = -1; bool es_oc = false; leido = true;
		while (fgets(l, sizeof l, f)) { unsigned long a, b, kb; char per[5];
			if (sscanf(l, "%lx-%lx %4s", &a, &b, per) == 3) { t = -1; for (int k = 0; k < n_trozos; k++) if (a >= trozos[k].a && b <= trozos[k].b) t = trozos[k].lib;
				es_oc = per[3] == 's' && oc_n && b - a == oc_n; if (es_oc) { n_oc++; oc_al = a % GRANDE == 0; } }
			else if (t >= 0 && sscanf(l, "AnonHugePages: %lu kB", &kb) == 1) *(t ? &t_lib : &t_php) += kb << 10;
			else if (es_oc && sscanf(l, "ShmemPmdMapped: %lu kB", &kb) == 1) oc_2m = kb << 10; }
		fclose(f); }
	char pg[64];
	add_assoc_string(return_value, "paginas_pedidas", pedido);
	if (!leido || n_oc != 1) snprintf(pg, sizeof pg, "texto=%s opcache=desconocido", !leido ? "desconocido" : t_php ? "2m" : "4k");
	else snprintf(pg, sizeof pg, "texto=%s opcache=%s", t_php ? "2m" : "4k", oc_2m ? "2m" : oc_al ? "alineada" : "normal");
	add_assoc_string(return_value, "paginas", pg);
	add_assoc_long(return_value, "texto_php_bytes_en_2m", t_php); add_assoc_long(return_value, "texto_biblioteca_bytes_en_2m", t_lib);
	if (prohibe_texto) add_assoc_bool(return_value, "texto_prohibido_por_el_sistema", 1);
	if (texto_fallo) add_assoc_bool(return_value, "texto_fallo", 1);
	add_assoc_long(return_value, "opcache_bytes_en_2m", oc_2m); add_assoc_long(return_value, "fallos_colapso", fallos_colapso);
	if (cuenta_internado) { zval z; da_internado(&z); add_assoc_zval(return_value, "internado", &z); }
	add_assoc_string(return_value, "marcador", marcador == &marcador_local ? "del_proceso" : "compartido"); add_assoc_bool(return_value, "aviso_por_peticion", !sin_activa);
	add_assoc_long(return_value, "enlazadas", marcador->enlazadas);
	add_assoc_long(return_value, "sin_version", marcador->sin_version);
	if (no_enlaza) add_assoc_long(return_value, "encontradas_sin_enlazar", marcador->sin_enlazar);
	add_assoc_long(return_value, "instrucciones_enlazadas", marcador->op_enlazados);
	add_assoc_long(return_value, "instrucciones_sin_version", marcador->op_sin);
	if (lib && lib->cuenta) {
		uint64_t t[NATIVO_PASO] = {0}; uint32_t k = 0;
		for (uint32_t i = 0; i < lib->n_fn; i++) { const uint64_t *c = lib->cuenta + NATIVO_PASO * i; for (int j = 0; j < NATIVO_PASO; j++) t[j] += c[j]; k += c[0] + c[2] != 0; }
		static const char *const nom[NATIVO_PASO - 1] = { "llamadas_nativas", "instrucciones_nativas", "reentradas", "delegadas_a_zend", "fines", "salidas_a_la_vm", "salidas_para_llamar" };
		for (int j = 0; j < NATIVO_PASO - 1; j++) add_assoc_long(return_value, nom[j], t[j]);
		uint64_t *rt = dlsym(RTLD_DEFAULT, "nativo_cuenta_rt"); if (rt) add_assoc_long(return_value, "delegadas_desde_rt", rt[0]);
		add_assoc_long(return_value, "funciones_ejecutadas", k);
	}
}
/* Solo para afinar: cuantas veces se llamo a cada manejador de Zend en este proceso. */
PHP_FUNCTION(nativo_perfil) {
	ZEND_PARSE_PARAMETERS_NONE(); array_init(return_value);
	uint64_t **p = lib ? dlsym(RTLD_DEFAULT, "nativo_perf") : NULL; if (!p) return;
	for (uint32_t i = 0; i < 8192; i++) if ((*p)[i]) { add_index_long(return_value, i, (*p)[i]); (*p)[i] = 0; }
}
/* Biblioteca generada con --cuenta, lo ejecutado por este proceso: «id entradas instrucciones llamadas reentradas a_zend fines salidas salidas_para_llamar»
   (entradas = llamadas + reentradas). La ultima linea, «rt 0 0 delegadas», son las delegaciones desde las rutinas de apoyo. Despues pone todo a cero. */
PHP_FUNCTION(nativo_cuenta) {
	ZEND_PARSE_PARAMETERS_NONE(); smart_str s = {0};
	if (lib && lib->cuenta) for (uint32_t i = 0; i < lib->n_fn; i++) {
		uint64_t *c = lib->cuenta + NATIVO_PASO * lib->fn[i].id; if (!c[1]) continue;
		smart_str_append_printf(&s, "%016lx " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT " " ZEND_ULONG_FMT "\n",
			lib->fn[i].h1 ^ rot(lib->fn[i].h2, 17), c[0] + c[2], c[1], c[0], c[2], c[3], c[4], c[5], c[6]);
		memset(c, 0, NATIVO_PASO * sizeof *c);
	}
	uint64_t *rt = lib && lib->cuenta ? dlsym(RTLD_DEFAULT, "nativo_cuenta_rt") : NULL;
	if (rt) { smart_str_append_printf(&s, "rt 0 0 " ZEND_ULONG_FMT "\n", rt[0]); rt[0] = 0; }
	RETURN_STR(smart_str_extract(&s));
}
/* Biblioteca compilada para perfilar: escribe ahora los contadores de gcc (los procesos hijos no lo hacen al terminar). */
PHP_FUNCTION(nativo_vuelca) {
	ZEND_PARSE_PARAMETERS_NONE(); void (*f)(void) = lib ? (void (*)(void)) dlsym(RTLD_DEFAULT, "nativo_vuelca_perfil") : NULL;
	if (f) f(); RETURN_BOOL(f != NULL);
}
/* Solo para afinar: direccion de cada manejador del interprete, para saber en que instrucciones se va el tiempo.
   La tabla de Zend no dice cuantos tiene: el limite lo pone quien arranca el servidor en NATIVO_MANEJADORES; sin esa variable no devuelve nada. */
PHP_FUNCTION(nativo_direcciones) {
	zend_long n; ZEND_PARSE_PARAMETERS_START(1, 1) Z_PARAM_LONG(n) ZEND_PARSE_PARAMETERS_END(); array_init(return_value);
	const char *lim = getenv("NATIVO_MANEJADORES"); zend_long m = lim ? atol(lim) : 0;
	for (zend_long i = 0; i < n && i < m; i++) { zend_op o; memset(&o, 0, sizeof o); o.handler = (const void *)(uintptr_t) i; zend_deserialize_opcode_handler(&o); add_index_long(return_value, i, (zend_long)(uintptr_t) o.handler); }
}
PHP_FUNCTION(nativo_es_nativa) {
	zend_fcall_info fci; zend_fcall_info_cache fcc;
	ZEND_PARSE_PARAMETERS_START(1, 1) Z_PARAM_FUNC(fci, fcc) ZEND_PARSE_PARAMETERS_END();
	RETURN_BOOL(fcc.function_handler->type == ZEND_USER_FUNCTION && ya_enlazado(&fcc.function_handler->op_array));
}
ZEND_BEGIN_ARG_WITH_RETURN_TYPE_INFO_EX(ai_info, 0, 0, IS_ARRAY, 0) ZEND_END_ARG_INFO()
ZEND_BEGIN_ARG_WITH_RETURN_TYPE_INFO_EX(ai_es, 0, 1, _IS_BOOL, 0) ZEND_ARG_TYPE_INFO(0, f, IS_CALLABLE, 0) ZEND_END_ARG_INFO()
ZEND_BEGIN_ARG_WITH_RETURN_TYPE_INFO_EX(ai_dir, 0, 1, IS_ARRAY, 0) ZEND_ARG_TYPE_INFO(0, n, IS_LONG, 0) ZEND_END_ARG_INFO()
ZEND_BEGIN_ARG_WITH_RETURN_TYPE_INFO_EX(ai_txt, 0, 0, IS_STRING, 0) ZEND_END_ARG_INFO()
ZEND_BEGIN_ARG_WITH_RETURN_TYPE_INFO_EX(ai_bool, 0, 0, _IS_BOOL, 0) ZEND_END_ARG_INFO()
static const zend_function_entry funciones[] = { PHP_FE(nativo_info, ai_info) PHP_FE(nativo_perfil, ai_info) PHP_FE(nativo_direcciones, ai_dir) PHP_FE(nativo_vuelca, ai_bool) PHP_FE(nativo_cuenta, ai_txt) PHP_FE(nativo_es_nativa, ai_es) PHP_FE_END };

static bool prohibidas(void) { char b[64] = ""; int f = open("/sys/kernel/mm/transparent_hugepage/enabled", O_RDONLY | O_CLOEXEC); if (f < 0) return true; ssize_t n = read(f, b, sizeof b - 1); close(f); return n <= 0 || strstr(b, "[never]"); }
static PHP_MINIT_FUNCTION(nativo) {
	const char *cin = getenv("NATIVO_CUENTA_INTERNADO"); cuenta_internado = cin && !strcmp(cin, "1");
	ini_graba = getenv("NATIVO_GRABA"); ini_lib = getenv("NATIVO_LIB"); ini_falta = getenv("NATIVO_FALTA");
	/* Para medir si cambiar la colocacion en memoria cambia la velocidad (sin biblioteca la extension no hace trabajo por peticion):
	   NATIVO_MARCADOR=si_hace_falta solo crea el contador compartido si se pide una biblioteca (si no, uno del proceso, que se queda a cero);
	   NATIVO_ACTIVA=si_hace_falta no deja a Zend el aviso de cada peticion cuando no hay nada que hacer en el. Por defecto, como siempre. */
	const char *mc = getenv("NATIVO_MARCADOR"), *ac = getenv("NATIVO_ACTIVA");
	marcador_justo = mc && !strcmp(mc, "si_hace_falta"); activa_justa = ac && !strcmp(ac, "si_hace_falta");
	/* NATIVO_ENLAZA=no (diagnostico): carga la biblioteca y busca cada funcion como siempre, pero no enlaza ninguna; separa cargarla de ejecutarla. */
	const char *en = getenv("NATIVO_ENLAZA"); no_enlaza = en && !strcmp(en, "no");
	if (marcador_justo && !(ini_lib && *ini_lib)) marcador = &marcador_local;
	else { marcador = mmap(NULL, sizeof *marcador, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0); if (marcador == MAP_FAILED) return FAILURE; }
	const char *pg = getenv("NATIVO_PAGINAS"), *tx = getenv("NATIVO_TEXTO"), *oc = getenv("NATIVO_OPCACHE"); bool todas = pg && !strcmp(pg, "2m");
	snprintf(pedido, sizeof pedido, "NATIVO_PAGINAS=%s NATIVO_TEXTO=%s NATIVO_OPCACHE=%s", pg ? pg : "-", tx ? tx : "-", oc ? oc : "-");
	sin_grandes = pg && !strcmp(pg, "4k");
	/* Con THP en «never», MADV_HUGEPAGE no sirve y copiar el codigo solo gastaria memoria; MADV_COLLAPSE de opcache no depende de ese ajuste. */
	texto_grande = !sin_grandes && (tx ? !strcmp(tx, "2m") : todas); if (texto_grande && prohibidas()) { texto_grande = false; prohibe_texto = true; }
	oc_colapsa = !sin_grandes && (oc ? !strcmp(oc, "2m") : todas); oc_alinea = oc_colapsa || (!sin_grandes && oc && !strcmp(oc, "alineada"));
	if (ini_graba && *ini_graba) fd_volcado = open(ini_graba, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0666);
	if (ini_falta && *ini_falta) fd_falta = open(ini_falta, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0666);
	return SUCCESS;
}
static PHP_MINFO_FUNCTION(nativo) {
	char b[64];
	php_info_print_table_start(); php_info_print_table_row(2, "Codigo nativo", lib ? "activo" : "apagado");
	snprintf(b, sizeof b, "%lu de %lu", marcador->enlazadas, marcador->enlazadas + marcador->sin_version); php_info_print_table_row(2, "Funciones enlazadas", b);
	php_info_print_table_end();
}
static zend_module_entry nativo_module_entry = { STANDARD_MODULE_HEADER, "nativo", funciones, PHP_MINIT(nativo), NULL, NULL, NULL, PHP_MINFO(nativo), "0.1", STANDARD_MODULE_PROPERTIES };

static int arranca(zend_extension *e) { return zend_startup_module(&nativo_module_entry); }
/* opcache reserva su memoria despues de nuestro ultimo aviso del arranque: el tramo se libera con la primera peticion de cada proceso. */
static void activa(void) { destapa(); engancha_internado(); }
/* Con el nucleo ya en marcha: aqui existen las tablas de manejadores y aun no hay procesos hijos. */
static zend_result (*post_previo)(void);
static zend_result post(void) { if (texto_grande && strcmp(sapi_module.name, "cli")) dl_iterate_phdr(primero_a_grandes, NULL); if (post_previo && post_previo() == FAILURE) return FAILURE; if (ini_lib && *ini_lib) carga(ini_lib); return SUCCESS; }
static int arranca2(zend_extension *e) {
	int r = arranca(e); post_previo = zend_post_startup_cb; zend_post_startup_cb = post; tapa();
	if (activa_justa && !tapon[0].p && !cuenta_internado) { e->activate = NULL; sin_activa = true; }   /* nada que destapar ni que enganchar */
	return r;
}

ZEND_DLEXPORT zend_extension zend_extension_entry = { .name = "nativo", .version = "0.1", .author = "", .URL = "", .copyright = "", .startup = arranca2, .activate = activa, .op_array_persist = nativo_persiste, .resource_number = -1 };
ZEND_DLEXPORT zend_extension_version_info extension_version_info = { ZEND_EXTENSION_API_NO, ZEND_EXTENSION_BUILD_ID };
