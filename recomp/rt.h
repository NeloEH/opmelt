/* Apoyo del codigo generado. r14 y r15 son los registros de la maquina virtual de Zend: todo el estado esta en ellos. */
#include "php.h"
#include "zend_execute.h"
#include "zend_vm.h"
#include "zend_closures.h"
#include "zend_exceptions.h"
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
AI int c_menor(opn a, opn b, int igual) {
	if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) return igual ? a.l <= b.l : a.l < b.l;
	if ((a.t == IS_LONG || a.t == IS_DOUBLE) && (b.t == IS_LONG || b.t == IS_DOUBLE)) {
		double x = a.t == IS_LONG ? (double) a.l : DBL(a), y = b.t == IS_LONG ? (double) b.l : DBL(b);
		return igual ? x <= y : x < y;
	}
	return -1;
}
AI int tipo_de(const zval *p) { return UNEXPECTED(Z_TYPE_P(p) == IS_REFERENCE) ? Z_TYPE_P(Z_REFVAL_P(p)) : Z_TYPE_P(p); }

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
