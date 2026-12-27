/* Apoyo del codigo generado. r14 y r15 son los registros de la maquina virtual de Zend: todo el estado esta en ellos. */
#include "php.h"
#include "zend_execute.h"
#include "zend_vm.h"
#include "zend_closures.h"
#include "zend_exceptions.h"
#include "zend_observer.h"
#include "SAPI.h"
#include <x86intrin.h>
register zend_execute_data *execute_data __asm__("%r14");
register const zend_op *opline __asm__("%r15");
#define X execute_data
#define OCULTO __attribute__((visibility("hidden")))
/* UNIDAD: todo en un solo archivo C, para que gcc decida con un perfil real que rutina conviene meter en linea y donde. */
#ifdef UNIDAD
# define COM static
# define RT static
#else
# define COM OCULTO
# define RT OCULTO __attribute__((hot))
#endif
#define AI static zend_always_inline
typedef void (*man_t)(void);
extern OCULTO man_t MAN[];
extern OCULTO uint64_t CUENTA[];
extern OCULTO uint64_t PERF[];
#define FUNCION(f) OCULTO __attribute__((used)) void f(uint32_t e)
#define ENT(n) do { B = opline - (n); goto L##n; } while (0)
#ifdef PERFIL
# define VEZ(c) __atomic_add_fetch(&PERF[7000 + (c)], 1, __ATOMIC_RELAXED)
# define H(i, h) do { __atomic_add_fetch(&PERF[h], 1, __ATOMIC_RELAXED); opline = B + (i); MAN[h](); } while (0)
# define HF H
#else
# define VEZ(c)
# define H(i, h) do { opline = B + (i); MAN[h](); } while (0)
# define HF(i, h) r_frio(B + (i), h)
#endif
/* Camino lento: al ser una llamada "fria", gcc lo saca del codigo que se ejecuta de seguido. */
COM __attribute__((cold, noinline)) void r_frio(const zend_op *o, uint32_t h);
/* --solo-bucles: todo empieza en PHP y cada bucle (o funcion corta) se gana el paso a codigo nativo. En su puerta se mira, vuelta a vuelta, cuanto hace de la anterior. Una vuelta
   seguida (menos de RITMO ticks del procesador, segun lo larga que sea) suma 1; una suelta, que es entrar desde otro sitio, resta PESO: traer el codigo del bucle a la cache del
   procesador cuesta mas de lo que ahorran unas pocas vueltas. Al llegar a A_FAVOR se queda en nativo; a -EN_CONTRA, se retira: se le devuelve su manejador de PHP y deja de costar. En la
   linea de ordenes se retira mucho mas tarde, porque el mismo proceso puede necesitarlo luego. El saldo y el veredicto son de todos los procesos (la extension hace compartidas las
   paginas de la seccion «juicio»); cada uno apunta lo suyo de cuando en cuando. Si dos escriben a la vez se pierde algo de la cuenta, y da igual. */
#ifndef PESO
# define PESO 60
#endif
#ifndef A_FAVOR
# define A_FAVOR 2000
#endif
#ifndef EN_CONTRA
# define EN_CONTRA (web ? 600 : 60000)
#endif
#ifndef RITMO   /* n: instrucciones de PHP que hay en el bucle. Unos 2500 ticks son 1 us */
# define RITMO(n) (2000 + 40 * (n))
#endif
typedef struct { uint32_t buenas; uint64_t t; } cuenta_t;
typedef struct { uint32_t v; int32_t saldo; } juicio_t;   /* v: 0 en estudio, 1 en nativo, 2 retirado */
#define JUICIO __attribute__((section("juicio")))
#define JUZGA(j, h, ritmo) if (UNEXPECTED(ju[j].v != 1) && r_juzga(&cu[j], &ju[j], h, ritmo)) return   /* ritmo 0: esta puerta no es el principio del bucle */
COM __attribute__((cold, noinline)) int r_juzga(cuenta_t *c, juicio_t *j, uint32_t h, uint32_t ritmo);
#define SI_SIGUE(i) if (UNEXPECTED(opline != B + (i))) return
#define SI_SIGUE_C(k, i) if (UNEXPECTED(opline != B + (i))) { CUENTA[k]++; return; }
/* Manejador de Zend llamado desde las rutinas de apoyo (rt.c). Con -DCONTAR (biblioteca --cuenta) se cuenta en nativo_cuenta_rt[0]; con -DPERFIL, en PERF. */
#if defined(CONTAR)
extern uint64_t nativo_cuenta_rt[];
# define MAN_D(h) (nativo_cuenta_rt[0]++, MAN[h]())
#elif defined(PERFIL)
# define MAN_D(h) (__atomic_add_fetch(&PERF[h], 1, __ATOMIC_RELAXED), MAN[h]())
#else
# define MAN_D(h) MAN[h]()
#endif
#define SALTA_SI(i) if (opline == B + (i)) goto L##i
/* Puerta: entra el interprete, corre la funcion nativa y sigue donde ella dejo el estado. Delante lleva su funcion y su entrada. */
#define PUERTA(f, id, k) __asm__(".pushsection puertas,\"ax\",@progbits\n.balign 16\n.quad " #f " - .\n.quad " #k "\n.globl P" #id "_" #k "\n.hidden P" #id "_" #k "\nP" #id "_" #k ":\n\tmovl $" #k ", %edi\n\tcall " #f "\n\tjmp *(%r15)\n.popsection\n");

/* Con OPMELT_ESPIA=1 al generar: cuenta por donde se sale de los registros y lo ensena al terminar (linea del archivo, modo, instruccion y motivo). Solo para buscar mejoras. */
typedef struct espia_t { uint64_t n; const char *q; uint32_t l, m, i, ya; struct espia_t *sig; } espia_t;
COM void r_espia(espia_t *e);
#define ESPIA(l, m, i, q) do { static espia_t e_ = { 0, q, l, m, i }; if (!e_.n++) r_espia(&e_); } while (0)

/* ---- operandos ---- */
#define V(off) ((zval *) ((char *) execute_data + (uint32_t) (off)))
#define K(i, rel) ((zval *) ((char *) (B + (i)) + (rel)))          /* literal: direccion relativa a la instruccion */
#define CACHE(off) (*(void **) ((char *) execute_data->run_time_cache + (uint32_t) (off)))
#define INTERRUMPE() UNEXPECTED(zend_atomic_bool_load_ex(&EG(vm_interrupt)))
AI void lit(zval *d, const zval *s) { memcpy(d, s, sizeof *d); }   /* literal en memoria compartida: sin contador */
typedef struct { uint32_t t; zend_long l; } opn;
AI opn VA(const zval *p) { opn o = { Z_TYPE_P(p), Z_LVAL_P(p) }; return o; }
AI opn KL(zend_long l) { opn o = { IS_LONG, l }; return o; }
AI opn KD(uint64_t l) { opn o = { IS_DOUBLE, (zend_long) l }; return o; }
AI double a_dbl(zend_long l) { double d; memcpy(&d, &l, 8); return d; }
#define DBL(o) a_dbl((o).l)
#define DE(o) ((o).t == IS_LONG ? (double) (o).l : DBL(o))   /* un numero, como decimal */
AI int c_menor(opn a, opn b, int igual) {
	if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) return igual ? a.l <= b.l : a.l < b.l;
	if ((a.t == IS_LONG || a.t == IS_DOUBLE) && (b.t == IS_LONG || b.t == IS_DOUBLE)) {
		double x = a.t == IS_LONG ? (double) a.l : DBL(a), y = b.t == IS_LONG ? (double) b.l : DBL(b);
		return igual ? x <= y : x < y;
	}
	return -1;
}
AI int tipo_de(const zval *p) { return UNEXPECTED(Z_TYPE_P(p) == IS_REFERENCE) ? Z_TYPE_P(Z_REFVAL_P(p)) : Z_TYPE_P(p); }

/* ---- version en registros (registros.rs) ---- */
#include <math.h>
#include "ext/standard/php_math.h"
#define DER(z) ({ zval *z_ = (z); UNEXPECTED(Z_ISREF_P(z_)) ? Z_REFVAL_P(z_) : z_; })
#define NUMERO(o) (((o).t & ~1u) == IS_LONG)   /* IS_LONG 4, IS_DOUBLE 5 */
#define UNA 6                                   /* tipo de un texto de un caracter: en l va el caracter */
AI opn KDd(double d) { opn o = { IS_DOUBLE, 0 }; memcpy(&o.l, &d, 8); return o; }
AI opn KB(zend_long l) { opn o = { IS_FALSE + (uint32_t) l, 0 }; return o; }
AI opn KC(zend_long l) { opn o = { UNA, l }; return o; }
AI opn KZ(void) { opn o = { IS_NULL, 0 }; return o; }
AI opn KN(void) { opn o = { IS_UNDEF, 0 }; return o; }
AI void esc_t(zval *p, opn o) { if (UNEXPECTED(o.t == UNA)) { ZVAL_CHAR(p, o.l); } else { Z_LVAL_P(p) = o.l; Z_TYPE_INFO_P(p) = o.t; } }
AI int una_letra(const zval *p) { return Z_TYPE_INFO_P(p) == IS_INTERNED_STRING_EX && Z_STRLEN_P(p) == 1; }
AI int lee_t(const zval *p, opn *o) { if (EXPECTED(Z_TYPE_INFO_P(p) <= IS_DOUBLE)) { o->t = Z_TYPE_INFO_P(p); o->l = Z_LVAL_P(p); return 1; } if (una_letra(p)) { o->t = UNA; o->l = (uint8_t) Z_STRVAL_P(p)[0]; return 1; } return 0; }
#define T_OP(n, f, op) AI int n(opn a, opn b, opn *r) { zend_long z; if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) { *r = UNEXPECTED(f(a.l, b.l, &z)) ? KDd((double) a.l op (double) b.l) : KL(z); return 1; } if (UNEXPECTED(!NUMERO(a) || !NUMERO(b))) return 0; *r = KDd(DE(a) op DE(b)); return 1; }
T_OP(t_add, __builtin_saddl_overflow, +) T_OP(t_sub, __builtin_ssubl_overflow, -) T_OP(t_mul, __builtin_smull_overflow, *)
/* Con numeros pequenos, la division decimal dice tambien si es exacta, y cuesta menos que la entera. */
AI int t_div(opn a, opn b, opn *r) {
	if (UNEXPECTED(!NUMERO(a) || !NUMERO(b))) return 0;
	double y = DE(b); if (UNEXPECTED(y == 0)) return 0; double q = DE(a) / y;
	if (a.t == IS_LONG && b.t == IS_LONG) {
		const zend_ulong m = 1ul << 52;
		if (EXPECTED((zend_ulong) a.l + m < 2 * m && (zend_ulong) b.l + m < 2 * m)) { zend_long z = (zend_long) q; if (z * b.l == a.l) { *r = KL(z); return 1; } }
		else { if (UNEXPECTED(b.l == -1)) return 0; if (a.l % b.l == 0) { *r = KL(a.l / b.l); return 1; } }
	}
	*r = KDd(q); return 1;
}
AI int t_verdad(opn a) { if (a.t == IS_LONG) return a.l != 0; if (a.t <= IS_TRUE) return a.t == IS_UNDEF ? -1 : a.t == IS_TRUE; if (a.t == UNA) return a.l != '0'; double d = DBL(a); return d != d ? -1 : d != 0; }
AI int t_ident(opn a, opn b) { if (UNEXPECTED(a.t == IS_UNDEF || b.t == IS_UNDEF)) return -1; return a.t == b.t && (a.t <= IS_TRUE || (a.t == IS_DOUBLE ? DBL(a) == DBL(b) : a.l == b.l)); }
AI int t_igual(opn a, opn b) { if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) return a.l == b.l; if (UNEXPECTED(!NUMERO(a) || !NUMERO(b))) return -1; return DE(a) == DE(b); }
/* a % b con la division de 32 bits cuando cabe: la de 64 cuesta mucho mas en muchos procesadores. */
#define resto(a, b) ({ zend_long a_ = (a), b_ = (b); !__builtin_constant_p(b_) && EXPECTED(((zend_ulong) a_ | (zend_ulong) b_) >> 32 == 0) ? (zend_long) ((uint32_t) a_ % (uint32_t) b_) : a_ % b_; })
/* Los datos de una tabla o de un texto a mano: elementos k[0..n), de los que se pueden cambiar en su sitio los primeros w; o las letras s[0..m). */
AI void vista(zval *z, zval **k, zend_ulong *n, zend_ulong *w, char **s, zend_ulong *m) {
	*k = NULL; *n = *w = *m = 0; *s = NULL;
	if (Z_TYPE_P(z) == IS_ARRAY) { HashTable *h = Z_ARRVAL_P(z); if (HT_IS_PACKED(h)) { *k = h->arPacked; *n = h->nNumUsed; if (GC_REFCOUNT(h) == 1 && !(GC_FLAGS(h) & (GC_IMMUTABLE | GC_PERSISTENT))) *w = *n; } }
	else if (Z_TYPE_P(z) == IS_STRING) { *s = Z_STRVAL_P(z); *m = Z_STRLEN_P(z); }
}
AI int cabe(zval *z, zend_ulong n, zend_ulong w) { if (UNEXPECTED(w != n) || UNEXPECTED(!n)) return 0; HashTable *h = Z_ARRVAL_P(z); return n < h->nTableSize && h->nNextFreeElement == (zend_long) n; }
COM zval *r_elem(zval *z, zend_long k); COM zval *r_elem_w(zval *z, zend_long k); COM int r_pon(zval *z, zend_long k, zval *v); COM int r_anade(zval *z, zval *v);
COM zval *r_elem_s(zval *z, const zval *k); COM zval *r_elem_ws(zval *z, const zval *k); COM int r_pon_s(zval *z, const zval *k, zval *v);
COM zval *r_elem_z(zval *z, const zval *k); COM zval *r_elem_wz(zval *z, const zval *k); COM int r_pon_z(zval *z, const zval *k, zval *v);
/* Un trozo de texto que se va a unir a otro; los numeros se escriben en b. */
typedef struct { const char *p; size_t n; char b[24]; } tro;
AI void tro_l(tro *t, zend_long l) { char *f = t->b + sizeof(t->b) - 1; t->p = zend_print_long_to_buf(f, l); t->n = f - t->p; }
AI void tro_c(tro *t, zend_long l) { t->b[0] = (char) l; t->p = t->b; t->n = 1; }
AI int tro_z(tro *t, const zval *z) { if (EXPECTED(Z_TYPE_P(z) == IS_STRING)) { t->p = Z_STRVAL_P(z); t->n = Z_STRLEN_P(z); return 1; } if (Z_TYPE_P(z) == IS_LONG) { tro_l(t, Z_LVAL_P(z)); return 1; } return 0; }
COM int r_pega(zval *z, const char *p, size_t n); COM int r_une(zval *r, zval *ta, zval *tb, const tro *a, const tro *b);
/* Cambiar un elemento por n, que ya es suyo; en g queda lo que habia. 0: no se puede y no ha cambiado nada. solo: lo de antes tiene que ser simple o un texto. */
COM int r_mete(zval *z, zend_long k, zval *n, zval *g, int solo); COM int r_mete_s(zval *z, const zval *k, zval *n, zval *g, int solo); COM int r_mete_z(zval *z, const zval *k, zval *n, zval *g, int solo);
/* Suelta un valor que no es un texto. Puede correr codigo de PHP: un destructor, o el recolector de ciclos si `raiz`. */
COM void r_tira(zval *g, int raiz);
COM int r_verdad_z(const zval *p); COM void r_cuerda(zval *r, const tro **t, int n);
/* Cuanto hay que saltar en un switch segun la tabla que hizo PHP: 0, al default; 1, a la instruccion siguiente, que va caso a caso; -1, que lo haga PHP. que: 0 enteros, 1 textos, 2 match. */
COM int r_salto(const zval *z, const zval *t, int que);
/* unset($z[$k]): en g queda lo que habia. Y array_key_exists($k, $z). */
COM int r_borra(zval *z, const zval *k, zval *g, int solo); COM int r_hay(const zval *z, const zval *k);
extern OCULTO zval NULO;
AI void quita(zval *n) { if (Z_REFCOUNTED_P(n)) GC_DELREF(Z_COUNTED_P(n)); }   /* deshace una copia: el original sigue vivo */
AI int verdad_z(const zval *p) { if (EXPECTED(Z_TYPE_P(p) == IS_LONG)) return Z_LVAL_P(p) != 0; if (Z_TYPE_P(p) <= IS_TRUE && EXPECTED(Z_TYPE_P(p) != IS_UNDEF)) return Z_TYPE_P(p) == IS_TRUE; return r_verdad_z(p); }
AI int es_txt(const zval *p, const char *k, size_t n) { return Z_TYPE_P(p) == IS_STRING ? Z_STRLEN_P(p) == n && (Z_STRVAL_P(p) == k || !memcmp(Z_STRVAL_P(p), k, n)) : UNEXPECTED(Z_TYPE_P(p) == IS_UNDEF) ? -1 : 0; }
AI int es_ent(const zval *p, zend_long k) { return Z_TYPE_P(p) == IS_LONG ? Z_LVAL_P(p) == k : UNEXPECTED(Z_TYPE_P(p) == IS_UNDEF) ? -1 : 0; }
AI int t_menor(opn a, opn b, int igual) { return a.t == UNA && b.t == UNA ? igual ? a.l <= b.l : a.l < b.l : a.t == UNA || b.t == UNA ? -1 : c_menor(a, b, igual); }   /* dos letras se ordenan por su codigo, tambien si son cifras */
/* Una tabla escrita en el codigo: [$a, $b] o ['x' => $a]. */
AI zend_array *tabla(uint32_t n, int claves) { zend_array *h = zend_new_array(n); if (claves) zend_hash_real_init_mixed(h); else zend_hash_real_init_packed(h); return h; }
AI int agrega(HashTable *h, zval *n) { if (EXPECTED(HT_IS_PACKED(h)) && EXPECTED(h->nNumUsed < h->nTableSize) && EXPECTED(h->nNextFreeElement == (zend_long) h->nNumUsed)) { ZVAL_COPY_VALUE(h->arPacked + h->nNumUsed, n); h->nNumUsed++; h->nNumOfElements++; h->nNextFreeElement++; return 1; } return zend_hash_next_index_insert(h, n) != NULL; }
/* La funcion que PHP encontro al llamar por primera vez es una de las suyas y se llama asi (el nombre corto: ninguna de un espacio de nombres mide lo mismo). */
AI int es_interna(const zend_function *g, size_t n) { return EXPECTED(g != NULL) && EXPECTED(g->type == ZEND_INTERNAL_FUNCTION) && EXPECTED(ZSTR_LEN(g->common.function_name) == n); }
AI zval *elem(zval *z, zend_long k) { if (EXPECTED(Z_TYPE_P(z) == IS_ARRAY) && EXPECTED(HT_IS_PACKED(Z_ARRVAL_P(z))) && EXPECTED((zend_ulong) k < Z_ARRVAL_P(z)->nNumUsed)) { zval *q = Z_ARRVAL_P(z)->arPacked + k; return UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF) ? NULL : q; } return r_elem(z, k); }
/* Igual, solo en una tabla: [$a, $b] = $x. */
AI zval *elem_l(zval *z, zend_long k) { return EXPECTED(Z_TYPE_P(z) == IS_ARRAY) ? elem(z, k) : NULL; }
AI int pon(zval *z, zend_long k, zval *v) {
	if (EXPECTED(Z_TYPE_P(z) == IS_ARRAY)) { HashTable *h = Z_ARRVAL_P(z);
		if (EXPECTED(HT_IS_PACKED(h)) && EXPECTED((zend_ulong) k < h->nNumUsed) && EXPECTED(GC_REFCOUNT(h) == 1) && EXPECTED(!(GC_FLAGS(h) & (GC_IMMUTABLE | GC_PERSISTENT)))) { zval *q = h->arPacked + k; if (EXPECTED(!Z_REFCOUNTED_P(q)) && EXPECTED(Z_TYPE_P(q) != IS_UNDEF)) { ZVAL_COPY_VALUE(q, v); return 1; } } }
	return r_pon(z, k, v);
}
AI zend_object *obj_de(zval *p) { p = DER(p); return EXPECTED(Z_TYPE_P(p) == IS_OBJECT) ? Z_OBJ_P(p) : NULL; }
AI zval *prop(zend_object *o, uint32_t cache) {
	void **c = &CACHE(cache);
	if (EXPECTED(o != NULL) && EXPECTED(o->ce == c[0]) && EXPECTED(IS_VALID_PROPERTY_OFFSET((uintptr_t) c[1]))) { zval *p = OBJ_PROP(o, (uintptr_t) c[1]); if (EXPECTED(Z_TYPE_INFO_P(p) != IS_UNDEF)) return p; }
	return NULL;
}
/* Propiedad que se va a cambiar y los tipos que admite. */
AI zval *prop_m(zend_object *o, uint32_t cache, uint32_t *m) { zval *p = prop(o, cache); if (UNEXPECTED(!p)) return NULL; zend_property_info *i = CACHE(cache + 16); *m = ~0u; if (i) { if (UNEXPECTED(i->flags & (ZEND_ACC_READONLY | ZEND_ACC_PPP_SET_MASK))) return NULL; *m = ZEND_TYPE_PURE_MASK(i->type); } return p; }
/* Lo mismo con una propiedad estatica ya encontrada. */
AI zval *estatica_m(zval *p, uint32_t cache, uint32_t *m) { if (UNEXPECTED(!p) || UNEXPECTED(Z_TYPE_P(p) == IS_UNDEF)) return NULL; zend_property_info *i = CACHE(cache + 16); *m = ~0u; if (i) { if (UNEXPECTED(i->flags & (ZEND_ACC_READONLY | ZEND_ACC_PPP_SET_MASK))) return NULL; if (ZEND_TYPE_IS_SET(i->type)) *m = ZEND_TYPE_PURE_MASK(i->type); } return p; }
/* Funciones puras como funciones de C. `aborta`: la ultima no se pudo terminar y hay que repetirla con PHP (no ha cambiado nada). */
extern OCULTO uint32_t aborta; extern OCULTO uintptr_t fin_pila;
#define PILA() ({ uintptr_t s_; __asm__("movq %%rsp, %0" : "=r"(s_)); s_; })
#define sin_pila() (PILA() < fin_pila)
AI int hueco_pila(void) { if (UNEXPECTED(!EG(stack_limit))) return 0; uintptr_t s = PILA(), m = ((uintptr_t) EG(stack_base) >> 1) + ((uintptr_t) EG(stack_limit) >> 1); if (UNEXPECTED(s < m)) return 0; fin_pila = s - m > (512u << 10) ? s - (512u << 10) : m; return 1; }
/* Tras un abandono la funcion de C descansa, cada vez el doble, para no repetir en balde un trabajo largo. */
#define CASTIGA(id) (CA##id = CA##id ? (CA##id < 1u << 24 ? CA##id * 2 : CA##id) : 256, NO##id = CA##id)
AI int es_estatica(const zend_function *g) { return g && (g->common.fn_flags & ZEND_ACC_STATIC); }
AI int por_valor(const zend_function *g) { if (UNEXPECTED(zend_observer_fcall_op_array_extension != -1)) return 0; for (uint32_t i = 0; i < g->common.num_args; i++) if (ZEND_ARG_SEND_MODE(&g->common.arg_info[i])) return 0; return !(g->common.fn_flags & (ZEND_ACC_DEPRECATED | ZEND_ACC_NODISCARD | ZEND_ACC_VARIADIC)); }

/* ---- rutinas compartidas ----
 * Los argumentos son desplazamientos en el marco, salvo los literales (puntero).
 * Las que devuelven int: 1 hecho, 0 que lo haga Zend. Las de condicion: 0, 1 o -1 si tiene que hacerlo Zend.
 * Si no pueden terminar, no tocan nada. */
typedef uint32_t u;
RT int r_verdad(u a); RT int r_verdad_t(u a); RT int r_vacio(u a); RT int r_tipo_t(u a, u masc);
RT int r_ident(zval *a, zval *b, int lib); RT int r_igual(zval *a, zval *b, int lib); RT int r_ident_txt(u a, const zval *k);
RT int r_copia_cv(u a, u r); RT int r_copia_var(u a, u r); RT int r_coal_cv(u a, u r);
RT int r_asig_cv(u d, u v); RT int r_asig_t(u d, u v); RT int r_asig_k(u d, const zval *k);
RT int r_send_cv(u a, u r); RT int r_send_cv_ex(u a, u r, u n); RT int r_send_t(u a, u r); RT int r_send_t_ex(u a, u r, u n); RT int r_send_k_ex(const zval *k, u r, u n);
RT int r_recvi(u a, const zval *k, u n); RT int r_vret(u a);
RT int r_init(u cache, u pila, u n); RT int r_init_nom(u cache, u n);
RT int r_met_this(u cache, u n); RT int r_met_cv(u ob, u cache, u n); RT int r_met_t(u ob, u cache, u n); RT int r_met_est(u cache, u n);
RT int r_do_icall(const zend_op *o, u r, u h); RT int r_do_ucall(const zend_op *o, u r, u h); RT int r_do_fcall(const zend_op *o, u r, u h); COM int r_do_otro(const zend_op *o, u h);
RT void r_ret_k(const zend_op *o, const zval *k, u h); RT void r_ret_cv(const zend_op *o, u a, u h); RT void r_ret_t(const zend_op *o, u a, u h);
RT int r_obj_this(u c, u r); RT int r_obj_cv(u ob, u c, u r); RT int r_obj_t(u ob, u c, u r);
RT int r_iobj(u ob, u c, int vacio); RT int r_iobj_t(u ob, u c, int vacio);
RT int r_aobj_k(u ob, u c, const zval *v); RT int r_aobj_cv(u ob, u c, u v); RT int r_aobj_t(u ob, u c, u v);
RT int r_free(u a); RT int r_count(u a, u r); RT int r_fer_cv(u a, u r);
RT int r_fe(u a, u v); RT int r_fek(u a, u v, u k); RT int r_fet(u a, u v); RT int r_fekt(u a, u v, u k);
RT int r_ccl(zend_class_entry *ce, u c, u r);
/* r_dim_<operacion><contenedor><clave>: r leer, s leer sin aviso, i isset, v empty; c variable, t temporal, k literal; s texto, l entero, v variable, t temporal. */
#define TODAS_DIM(M) CADA(M, r) CADA(M, s) CADA(M, i) CADA(M, v)
#define CADA(M, o) CADA2(M, o, c, u) CADA2(M, o, t, u) CADA2(M, o, k, zval *)
#define CADA2(M, o, c, tc) M(o, c, tc, s, const zval *) M(o, c, tc, l, zend_long) M(o, c, tc, v, u) M(o, c, tc, t, u)
#define DECL(o, c, tc, k, tk) RT int r_dim_##o##c##k(tc a, tk b, u r);
TODAS_DIM(DECL)
/* r_adim_<clave><valor>: $a[clave] = valor con $a variable y la clave ya presente. Clave s texto, l entero, v variable, t temporal; valor k literal, c variable, t temporal. */
#define TODAS_ADIM(M) ADIM2(M, k, const zval *) ADIM2(M, c, u) ADIM2(M, t, u)
#define ADIM2(M, x, tx) M(s, const zval *, x, tx) M(l, zend_long, x, tx) M(v, u, x, tx) M(t, u, x, tx)
#define DECLA(k, tk, v, tv) RT int r_adim_##k##v(u a, tk b, tv c);
TODAS_ADIM(DECLA)
#ifdef UNIDAD
# include "rt.c"
#endif
