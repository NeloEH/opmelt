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

typedef struct { uint64_t enlazadas, sin_version, op_enlazados, op_sin; } nativo_marcador;
static nativo_marcador *marcador;
static const nativo_lib *lib;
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
static size_t compartida_en_grandes;
static void agranda_compartida(const void *p) {
	static uintptr_t ini, fin, hecho;
	if (sin_grandes || (hecho && (uintptr_t) p < hecho && (uintptr_t) p >= ini)) return;
	if (!hecho || (uintptr_t) p < ini || (uintptr_t) p >= fin) {
		FILE *f = fopen("/proc/self/maps", "r"); char l[512]; ini = fin = 0; if (!f) { sin_grandes = true; return; }
		while (fgets(l, sizeof l, f)) { unsigned long a, b; char per[5]; if (sscanf(l, "%lx-%lx %4s", &a, &b, per) == 3 && (uintptr_t) p >= a && (uintptr_t) p < b) { if (per[3] == 's') { ini = (a + GRANDE - 1) & ~(GRANDE - 1); fin = b & ~(GRANDE - 1); } break; } }
		fclose(f); hecho = ini; if (fin <= ini) { sin_grandes = true; return; }
	}
	/* Solo bloques ya llenos, y pocos por llamada: se hace con el bloqueo de opcache tomado. */
	static int fallos;
	for (int i = 0; i < 4 && hecho < fin && hecho + GRANDE <= (uintptr_t) p; i++) {
		if (!madvise((void *) hecho, GRANDE, MADV_COLLAPSE)) compartida_en_grandes += GRANDE;
		else if ((errno == ENOMEM || errno == EAGAIN || errno == EBUSY) && ++fallos < 32) return; /* falta de memoria pasajera: se reintenta en la siguiente */
		hecho += GRANDE; /* hecha; o vacia o nucleo antiguo, y se queda en paginas de 4 KB */
	}
}
/* Las paginas grandes exigen una direccion multiplo de 2 MB, y opcache acepta la que le den entre 1 y 2 GB. Mientras arranca se ocupa todo ese tramo salvo un hueco alineado, para que caiga ahi. */
#ifndef MAP_FIXED_NOREPLACE
# define MAP_FIXED_NOREPLACE 0x100000
#endif
static struct { char *p; size_t n; } tapon[2];
static void destapa(void) { for (int i = 0; i < 2; i++) if (tapon[i].p) { munmap(tapon[i].p, tapon[i].n); tapon[i].p = NULL; } }
static void tapa(void) {
	const uintptr_t ini = 0x40000000ul, hueco = 0x44000000ul, fin = 0x80000000ul; /* el nucleo empieza a buscar hasta 32 MB despues de «ini» */
	zend_long mb = 128; if (cfg_get_long("opcache.memory_consumption", &mb) == FAILURE) mb = 128; /* opcache aun no ha registrado sus opciones */
	size_t n = mb >= 8 && mb < 4096 ? (size_t) mb << 20 : 0;
	struct rlimit l; if (getrlimit(RLIMIT_AS, &l) || l.rlim_cur != RLIM_INFINITY) return; /* el tramo cuenta como memoria virtual: con limite no se arriesga */
	if (sin_grandes || !n || n % GRANDE || hueco + n + GRANDE >= fin) return;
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
		if (f) {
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
static int a_grandes(struct dl_phdr_info *i, size_t n, void *d) {
	if (i->dlpi_addr != (ElfW(Addr)) d) return 0;
	for (int k = 0; k < i->dlpi_phnum; k++) {
		const ElfW(Phdr) *p = &i->dlpi_phdr[k];
		if (p->p_type != PT_LOAD || !(p->p_flags & PF_X)) continue;
		uintptr_t a = (i->dlpi_addr + p->p_vaddr + GRANDE - 1) & ~(GRANDE - 1), b = (i->dlpi_addr + p->p_vaddr + p->p_memsz) & ~(GRANDE - 1);
		if (b <= a) continue;
		char *m = mmap(NULL, b - a + GRANDE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		if (m == MAP_FAILED) return 1;
		char *c = (char *) (((uintptr_t) m + GRANDE - 1) & ~(GRANDE - 1));
		if (c > m) munmap(m, c - m);
		if (c < m + GRANDE) munmap(c + (b - a), m + GRANDE - c);
		if (madvise(c, b - a, MADV_HUGEPAGE)) { munmap(c, b - a); return 1; }
		memcpy(c, (void *) a, b - a);
		if (mprotect(c, b - a, PROT_READ | PROT_EXEC) || mremap(c, b - a, b - a, MREMAP_MAYMOVE | MREMAP_FIXED, (void *) a) == MAP_FAILED) { munmap(c, b - a); return 1; }
		en_grandes += b - a;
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
	if (!sin_grandes) { struct link_map *lm; if (!dlinfo(d, RTLD_DI_LINKMAP, &lm)) dl_iterate_phdr(a_grandes, (void *) lm->l_addr); }
	lib = l;
}

PHP_FUNCTION(nativo_info) {
	ZEND_PARSE_PARAMETERS_NONE();
	array_init(return_value);
	add_assoc_bool(return_value, "activo", lib != NULL);
	if (motivo) add_assoc_string(return_value, "apagado_por", motivo);
	add_assoc_long(return_value, "funciones_en_biblioteca", lib ? lib->n_fn : 0);
	add_assoc_long(return_value, "bytes_en_paginas_grandes", en_grandes);
	add_assoc_long(return_value, "bytes_compartidos_en_paginas_grandes", compartida_en_grandes);
	add_assoc_long(return_value, "enlazadas", marcador->enlazadas);
	add_assoc_long(return_value, "sin_version", marcador->sin_version);
	add_assoc_long(return_value, "instrucciones_enlazadas", marcador->op_enlazados);
	add_assoc_long(return_value, "instrucciones_sin_version", marcador->op_sin);
	if (lib && lib->cuenta) { uint64_t t = 0; uint32_t k = 0; for (uint32_t i = 0; i < lib->n_fn; i++) { t += lib->cuenta[2 * i]; k += lib->cuenta[2 * i] != 0; } add_assoc_long(return_value, "entradas_nativas", t); add_assoc_long(return_value, "funciones_ejecutadas", k); }
}
/* Solo para afinar: cuantas veces se llamo a cada manejador de Zend en este proceso. */
PHP_FUNCTION(nativo_perfil) {
	ZEND_PARSE_PARAMETERS_NONE(); array_init(return_value);
	uint64_t **p = lib ? dlsym(RTLD_DEFAULT, "nativo_perf") : NULL; if (!p) return;
	for (uint32_t i = 0; i < 8192; i++) if ((*p)[i]) { add_index_long(return_value, i, (*p)[i]); (*p)[i] = 0; }
}
/* Biblioteca generada con --cuenta: «id entradas instrucciones» de lo ejecutado por este proceso; despues pone a cero. */
PHP_FUNCTION(nativo_cuenta) {
	ZEND_PARSE_PARAMETERS_NONE(); smart_str s = {0};
	if (lib && lib->cuenta) for (uint32_t i = 0; i < lib->n_fn; i++) {
		uint64_t *c = lib->cuenta + 2 * lib->fn[i].id; if (!c[1]) continue;
		smart_str_append_printf(&s, "%016lx " ZEND_ULONG_FMT " " ZEND_ULONG_FMT "\n", lib->fn[i].h1 ^ rot(lib->fn[i].h2, 17), c[0], c[1]); c[0] = c[1] = 0;
	}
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

/* Con las paginas grandes prohibidas en el sistema, copiar el codigo solo gastaria memoria. */
static bool prohibidas(void) { char b[64] = ""; int f = open("/sys/kernel/mm/transparent_hugepage/enabled", O_RDONLY | O_CLOEXEC); if (f < 0) return true; ssize_t n = read(f, b, sizeof b - 1); close(f); return n <= 0 || strstr(b, "[never]"); }
static PHP_MINIT_FUNCTION(nativo) {
	marcador = mmap(NULL, sizeof *marcador, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	if (marcador == MAP_FAILED) return FAILURE;
	ini_graba = getenv("NATIVO_GRABA"); ini_lib = getenv("NATIVO_LIB"); ini_falta = getenv("NATIVO_FALTA");
	const char *pg = getenv("NATIVO_PAGINAS"); sin_grandes = (pg && !strcmp(pg, "4k")) || prohibidas();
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
static void activa(void) { destapa(); }
/* Con el nucleo ya en marcha: aqui existen las tablas de manejadores y aun no hay procesos hijos. */
static zend_result (*post_previo)(void);
static zend_result post(void) { if (!sin_grandes && strcmp(sapi_module.name, "cli")) dl_iterate_phdr(primero_a_grandes, NULL); if (post_previo && post_previo() == FAILURE) return FAILURE; if (ini_lib && *ini_lib) carga(ini_lib); return SUCCESS; }
static int arranca2(zend_extension *e) { int r = arranca(e); post_previo = zend_post_startup_cb; zend_post_startup_cb = post; tapa(); return r; }

ZEND_DLEXPORT zend_extension zend_extension_entry = { .name = "nativo", .version = "0.1", .author = "", .URL = "", .copyright = "", .startup = arranca2, .activate = activa, .op_array_persist = nativo_persiste, .resource_number = -1 };
ZEND_DLEXPORT zend_extension_version_info extension_version_info = { ZEND_EXTENSION_API_NO, ZEND_EXTENSION_BUILD_ID };
