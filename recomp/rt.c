/* Rutinas compartidas por todo el codigo generado: pequenas y juntas, para que siempre esten en la cache del procesador. */
#ifndef UNIDAD
# include "rt.h"
#endif
extern OCULTO char __start_puertas[], __stop_puertas[];
/* En una puerta sin veredicto favorable. 0: adelante en nativo; 1: ya lo ha hecho PHP, o lo hara al volver a leer su manejador. */
COM int r_juzga(cuenta_t *c, juicio_t *j, u h, u ritmo) {
	static int fija = -1, web = -1; uint32_t v = __atomic_load_n(&j->v, __ATOMIC_RELAXED);
	if (!v && ritmo) {
		uint64_t t = __rdtsc(); bool seguida = t - c->t < ritmo; c->t = t; if (seguida) c->buenas++;
		if (!seguida || c->buenas >= 200) {
			if (web < 0) web = strcmp(sapi_module.name, "cli") != 0;
			int32_t s = __atomic_add_fetch(&j->saldo, (int32_t) c->buenas - (seguida ? 0 : PESO), __ATOMIC_RELAXED); c->buenas = 0;
			uint32_t n = s >= A_FAVOR ? 1 : s <= -(EN_CONTRA) ? 2 : 0; if (n) { __atomic_compare_exchange_n(&j->v, &v, n, 0, __ATOMIC_RELAXED, __ATOMIC_RELAXED); v = __atomic_load_n(&j->v, __ATOMIC_RELAXED); }   /* el primer veredicto vale */
		}
	}
	if (v == 1) return 0;
	if (v == 2) {
		if (fija < 0) fija = zend_ini_long("opcache.protect_memory", sizeof("opcache.protect_memory") - 1, 0) != 0;
		if (!fija) { zend_op o; o.handler = (const void *)(uintptr_t) h; zend_deserialize_opcode_handler(&o); __atomic_store_n((const void **) &opline->handler, o.handler, __ATOMIC_RELAXED); return 1; }
	}
	MAN[h](); return 1;   /* en estudio, o con la memoria de opcache en solo lectura */
}
static espia_t *espias;
static __attribute__((destructor)) void ensena(void) { for (espia_t *e = espias; e; e = e->sig) fprintf(stderr, "ESPIA %10lu linea %u modo %u op %u %s\n", e->n, e->l, e->m, e->i, e->q); }
COM void r_espia(espia_t *e) { e->sig = espias; espias = e; }
COM void r_frio(const zend_op *o, u h) { opline = o; MAN[h](); }

/* ---- valores ---- */
AI int verdad(const zval *p) {
	uint32_t t = Z_TYPE_P(p);
	if (t <= IS_TRUE) return t == IS_UNDEF ? -1 : t == IS_TRUE;
	if (t == IS_LONG) return Z_LVAL_P(p) != 0;
	if (t == IS_STRING) return Z_STRLEN_P(p) > 1 || (Z_STRLEN_P(p) == 1 && Z_STRVAL_P(p)[0] != '0');
	if (t == IS_ARRAY) return zend_hash_num_elements(Z_ARRVAL_P(p)) != 0;
	if (t == IS_DOUBLE) return zend_isnan(Z_DVAL_P(p)) ? -1 : Z_DVAL_P(p) != 0.0; /* NAN avisa */
	return -1;
}
/* Soltar un valor sin que pueda ejecutarse codigo PHP: ni destructores ni el recolector de ciclos, que puede saltar al apuntar un candidato nuevo. */
AI int compartido(zend_refcounted *q) { return GC_REFCOUNT(q) > 1 && !GC_MAY_LEAK(q); }
AI int soltable(const zval *p) { return !Z_REFCOUNTED_P(p) || Z_TYPE_P(p) == IS_STRING || (Z_TYPE_P(p) != IS_REFERENCE && compartido(Z_COUNTED_P(p))); }
AI void suelta(zval *p) {
	if (!Z_REFCOUNTED_P(p)) return;
	if (Z_TYPE_P(p) == IS_STRING) zend_string_release_ex(Z_STR_P(p), 0);
	else GC_DELREF(Z_COUNTED_P(p));
}
COM int r_verdad(u a) { const zval *p = V(a); if (Z_ISREF_P(p)) p = Z_REFVAL_P(p); return verdad(p); }
COM int r_verdad_t(u a) { zval *p = V(a); if (!soltable(p)) return -1; int r = verdad(p); if (r >= 0) suelta(p); return r; }
COM int r_vacio(u a) { const zval *p = V(a); if (Z_ISREF_P(p)) p = Z_REFVAL_P(p); if (Z_TYPE_P(p) <= IS_FALSE) return 1; int r = verdad(p); return r < 0 ? -1 : !r; }
COM int r_tipo_t(u a, u m) { zval *p = V(a); uint32_t t = Z_TYPE_P(p); if (t == IS_UNDEF || t >= IS_RESOURCE || !soltable(p)) return -1; suelta(p); return (m >> t) & 1; }
AI int identico(const zval *a, const zval *b) {
	uint32_t t = Z_TYPE_P(a), w = Z_TYPE_P(b);
	if (UNEXPECTED(t == IS_REFERENCE || w == IS_REFERENCE || t == IS_UNDEF || w == IS_UNDEF)) return -1;
	if (t != w) return 0;
	if (t <= IS_TRUE) return 1;
	if (t == IS_LONG) return Z_LVAL_P(a) == Z_LVAL_P(b);
	if (t == IS_STRING) return zend_string_equals(Z_STR_P(a), Z_STR_P(b));
	if (t == IS_DOUBLE) return Z_DVAL_P(a) == Z_DVAL_P(b);
	return t == IS_OBJECT ? Z_OBJ_P(a) == Z_OBJ_P(b) : -1;
}
#define CONDICION(expr) if (((lib & 1) && !soltable(a)) || ((lib & 2) && !soltable(b)) || (lib == 3 && Z_TYPE_P(a) > IS_STRING && Z_TYPE_P(a) == Z_TYPE_P(b) && Z_COUNTED_P(a) == Z_COUNTED_P(b))) return -1; int r = expr; if (r >= 0) { if (lib & 1) suelta(a); if (lib & 2) suelta(b); } return r
COM int r_ident(zval *a, zval *b, int lib) { CONDICION(identico(a, b)); }
COM int r_ident_txt(u a, const zval *k) { const zval *p = V(a); if (Z_ISREF_P(p)) p = Z_REFVAL_P(p); return Z_TYPE_P(p) == IS_STRING ? zend_string_equals(Z_STR_P(p), Z_STR_P(k)) : Z_TYPE_P(p) == IS_UNDEF ? -1 : 0; }
AI int igual(const zval *a, const zval *b) {
	if (Z_TYPE_P(a) != Z_TYPE_P(b)) return -1;
	if (Z_TYPE_P(a) == IS_LONG) return Z_LVAL_P(a) == Z_LVAL_P(b);
	if (Z_TYPE_P(a) == IS_STRING) return zend_fast_equal_strings(Z_STR_P(a), Z_STR_P(b));
	return Z_TYPE_P(a) == IS_DOUBLE ? Z_DVAL_P(a) == Z_DVAL_P(b) : -1;
}
COM int r_igual(zval *a, zval *b, int lib) { CONDICION(igual(a, b)); }

/* ---- copias y asignaciones ---- */
COM int r_copia_cv(u a, u r) { zval *s = V(a); if (UNEXPECTED(Z_TYPE_P(s) == IS_UNDEF)) return 0; ZVAL_COPY_DEREF(V(r), s); return 1; }
COM int r_copia_var(u a, u r) { zval *s = V(a); if (UNEXPECTED(Z_ISREF_P(s))) return 0; ZVAL_COPY_VALUE(V(r), s); return 1; }
COM int r_coal_cv(u a, u r) { zval *s = V(a); ZVAL_DEREF(s); if (Z_TYPE_P(s) <= IS_NULL) return 0; ZVAL_COPY(V(r), s); return 1; }
COM int r_asig_cv(u dd, u vv) {
	zval *d = V(dd), *v = V(vv); if (UNEXPECTED(Z_TYPE_P(v) == IS_UNDEF) || UNEXPECTED(!soltable(d))) return 0;
	zval g; ZVAL_COPY_VALUE(&g, d); ZVAL_COPY_DEREF(d, v); suelta(&g); return 1;
}
COM int r_asig_t(u dd, u vv) { zval *d = V(dd), *v = V(vv); if (UNEXPECTED(Z_ISREF_P(v)) || UNEXPECTED(!soltable(d))) return 0; suelta(d); ZVAL_COPY_VALUE(d, v); return 1; }
COM int r_asig_k(u dd, const zval *k) { zval *d = V(dd); if (UNEXPECTED(!soltable(d))) return 0; suelta(d); ZVAL_COPY(d, k); return 1; }

/* ---- argumentos ---- */
COM int r_send_cv(u a, u r) { zval *s = V(a); if (UNEXPECTED(Z_TYPE_P(s) == IS_UNDEF)) return 0; ZVAL_COPY_DEREF(ZEND_CALL_VAR(X->call, r), s); return 1; }
COM int r_send_cv_ex(u a, u r, u n) { if (UNEXPECTED(ARG_SHOULD_BE_SENT_BY_REF(X->call->func, n))) return 0; return r_send_cv(a, r); }
COM int r_send_t(u a, u r) { zval *s = V(a); if (UNEXPECTED(Z_ISREF_P(s))) return 0; ZVAL_COPY_VALUE(ZEND_CALL_VAR(X->call, r), s); return 1; }
COM int r_send_t_ex(u a, u r, u n) { if (UNEXPECTED(ARG_SHOULD_BE_SENT_BY_REF(X->call->func, n))) return 0; return r_send_t(a, r); }
COM int r_send_k_ex(const zval *k, u r, u n) { if (UNEXPECTED(ARG_MUST_BE_SENT_BY_REF(X->call->func, n))) return 0; ZVAL_COPY(ZEND_CALL_VAR(X->call, r), k); return 1; }
COM int r_recvi(u a, const zval *k, u n) {
	zval *p = V(a);
	if (n > ZEND_CALL_NUM_ARGS(X)) { ZVAL_COPY(p, k); return 1; }
	return !(X->func->common.fn_flags & ZEND_ACC_HAS_TYPE_HINTS) || ZEND_TYPE_CONTAINS_CODE(X->func->common.arg_info[n - 1].type, Z_TYPE_P(p));
}
COM int r_vret(u a) { zval *v = V(a); return Z_TYPE_P(v) != IS_INDIRECT && ZEND_TYPE_CONTAINS_CODE(X->func->common.arg_info[-1].type, Z_TYPE_P(v)); }

/* ---- preparar llamadas ---- */
#define NORM ZEND_CALL_NESTED_FUNCTION
AI int apila(zend_execute_data *c) { c->prev_execute_data = X->call; X->call = c; return 1; }
COM int r_init(u cache, u pila, u n) { zend_function *f = CACHE(cache); if (UNEXPECTED(!f)) return 0; return apila(zend_vm_stack_push_call_frame_ex(pila, NORM, f, n, NULL)); }
COM int r_init_nom(u cache, u n) { zend_function *f = CACHE(cache); if (UNEXPECTED(!f)) return 0; return apila(zend_vm_stack_push_call_frame(NORM, f, n, NULL)); }
AI int met(zend_object *ob, u cache, u n, u inf, int suma) {
	void **c = &CACHE(cache); if (UNEXPECTED(ob->ce != c[0])) return 0;
	zend_function *f = c[1]; if (UNEXPECTED(f->common.fn_flags & ZEND_ACC_STATIC)) return 0;
	if (suma) GC_ADDREF(ob);
	return apila(zend_vm_stack_push_call_frame(inf, f, n, ob));
}
COM int r_met_this(u cache, u n) { return met(Z_OBJ(X->This), cache, n, NORM | ZEND_CALL_HAS_THIS, 0); }
COM int r_met_cv(u o, u cache, u n) { zval *p = V(o); ZVAL_DEREF(p); if (UNEXPECTED(Z_TYPE_P(p) != IS_OBJECT)) return 0; return met(Z_OBJ_P(p), cache, n, NORM | ZEND_CALL_HAS_THIS | ZEND_CALL_RELEASE_THIS, 1); }
COM int r_met_t(u o, u cache, u n) { zval *p = V(o); if (UNEXPECTED(Z_TYPE_P(p) != IS_OBJECT)) return 0; return met(Z_OBJ_P(p), cache, n, NORM | ZEND_CALL_HAS_THIS | ZEND_CALL_RELEASE_THIS, 0); }
COM int r_met_est(u cache, u n) { void **c = &CACHE(cache); zend_function *f = c[1]; if (UNEXPECTED(!f) || UNEXPECTED(!(f->common.fn_flags & ZEND_ACC_STATIC))) return 0; return apila(zend_vm_stack_push_call_frame(NORM, f, n, c[0])); }

/* ---- llamar y volver ---- */
/* Llamada directa de nativa a nativa. Solo usa media pila de C: en recursiones mas hondas lleva la cuenta el interprete.
   Como todo el estado esta en r14/r15, basta con que la instruccion sea la esperada para poder seguir en quien llamo. */
AI int entra(const zend_op *sig) {
	const char *p = (const char *) opline->handler;
	if (EXPECTED((size_t) (p - __start_puertas) < (size_t) (__stop_puertas - __start_puertas)) && EXPECTED((uintptr_t) __builtin_frame_address(0) > ((uintptr_t) EG(stack_base) >> 1) + ((uintptr_t) EG(stack_limit) >> 1)) && EXPECTED(EG(stack_limit) != NULL))
		((void (*)(uint32_t)) (p - 16 + *(const int64_t *) (p - 16)))(*(const uint32_t *) (p - 8));
	return EXPECTED(opline == sig);
}
AI int usuario(const zend_op *o, zend_execute_data *c, zval *ret) {
	zend_op_array *a = &c->func->op_array; const zend_op *op = a->opcodes; uint32_t n = ZEND_CALL_NUM_ARGS(c), k = n, fin = a->last_var;
	X->opline = o; X->call = c->prev_execute_data; c->prev_execute_data = X;
	c->call = NULL; c->return_value = ret;
	if (EXPECTED(!(a->fn_flags & ZEND_ACC_HAS_TYPE_HINTS))) op += n;
	for (zval *z = ZEND_CALL_VAR_NUM(c, k); k < fin; k++, z++) ZVAL_UNDEF(z);
	c->run_time_cache = RUN_TIME_CACHE(a);
	EG(current_execute_data) = c; execute_data = c; opline = op;
	return entra(o + 1);
}
static zend_never_inline int por_zend(const zend_op *o, u h) {
	zend_execute_data *x = execute_data; opline = o; MAN_D(h);
	if (EXPECTED(opline == o + 1)) return 1;
	return execute_data != x ? entra(o + 1) : 0;
}
COM int r_do_otro(const zend_op *o, u h) { return por_zend(o, h); }
COM int r_do_ucall(const zend_op *o, u r, u h) {
	zend_execute_data *c = X->call;
	if (UNEXPECTED(ZEND_CALL_NUM_ARGS(c) > c->func->common.num_args) || INTERRUMPE()) return por_zend(o, h);
	return usuario(o, c, r ? V(r) : NULL);
}
COM int r_do_icall(const zend_op *o, u r, u h) {
	zend_execute_data *c = X->call; zval tmp, *ret = r ? V(r) : &tmp; (void) h;
	X->opline = o; X->call = c->prev_execute_data; c->prev_execute_data = X; EG(current_execute_data) = c;
	ZVAL_NULL(ret);
	c->func->internal_function.handler(c, ret);
	if (INTERRUMPE()) zend_fcall_interrupt(c);
	EG(current_execute_data) = X;
	zend_vm_stack_free_args(c);
	uint32_t inf = ZEND_CALL_INFO(c);
	if (UNEXPECTED(inf & (ZEND_CALL_HAS_EXTRA_NAMED_PARAMS | ZEND_CALL_ALLOCATED))) {
		if (inf & ZEND_CALL_HAS_EXTRA_NAMED_PARAMS) zend_free_extra_named_params(c->extra_named_params);
		zend_vm_stack_free_call_frame_ex(inf, c);
	} else EG(vm_stack_top) = (zval *) c;
	if (!r) i_zval_ptr_dtor(ret);
	if (UNEXPECTED(EG(exception))) { zend_rethrow_exception(X); opline = X->opline; return 0; }
	return 1;
}
COM int r_do_fcall(const zend_op *o, u r, u h) {
	zend_execute_data *c = X->call; zend_function *f = c->func;
	if (UNEXPECTED(f->common.fn_flags & (ZEND_ACC_DEPRECATED | ZEND_ACC_CALL_VIA_TRAMPOLINE | (r ? 0 : ZEND_ACC_NODISCARD)))) return por_zend(o, h);
	if (f->type == ZEND_USER_FUNCTION) {
		if (UNEXPECTED(ZEND_CALL_NUM_ARGS(c) > f->common.num_args) || INTERRUMPE()) return por_zend(o, h);
		return usuario(o, c, r ? V(r) : NULL);
	}
	zval tmp, *ret = r ? V(r) : &tmp;
	X->opline = o; X->call = c->prev_execute_data; c->prev_execute_data = X; EG(current_execute_data) = c;
	ZVAL_NULL(ret);
	if (EXPECTED(!zend_execute_internal)) f->internal_function.handler(c, ret); else zend_execute_internal(c, ret);
	if (INTERRUMPE()) zend_fcall_interrupt(c);
	EG(current_execute_data) = X;
	zend_vm_stack_free_args(c);
	if (UNEXPECTED(ZEND_CALL_INFO(c) & ZEND_CALL_HAS_EXTRA_NAMED_PARAMS)) zend_free_extra_named_params(c->extra_named_params);
	if (!r) i_zval_ptr_dtor(ret);
	if (ZEND_CALL_INFO(c) & ZEND_CALL_RELEASE_THIS) OBJ_RELEASE(Z_OBJ(c->This));
	zend_vm_stack_free_call_frame(c);
	if (UNEXPECTED(EG(exception))) { zend_rethrow_exception(X); opline = X->opline; return 0; }
	return 1;
}
#define RAROS (ZEND_CALL_CODE | ZEND_CALL_TOP | ZEND_CALL_HAS_SYMBOL_TABLE | ZEND_CALL_FREE_EXTRA_ARGS | ZEND_CALL_ALLOCATED | ZEND_CALL_HAS_EXTRA_NAMED_PARAMS)
#define NORMAL() if (UNEXPECTED(ZEND_CALL_INFO(X) & RAROS)) { opline = o; MAN_D(h); return; } zval *d = X->return_value; X->opline = o
AI void sale(void) {
	zend_execute_data *x = X, *p = x->prev_execute_data;
	EG(current_execute_data) = p;
	zval *cv = ZEND_CALL_VAR_NUM(x, 0); for (int n = x->func->op_array.last_var; n; n--, cv++) i_zval_ptr_dtor(cv);
	uint32_t inf = ZEND_CALL_INFO(x);
	if (inf & ZEND_CALL_RELEASE_THIS) OBJ_RELEASE(Z_OBJ(x->This));
	else if (inf & ZEND_CALL_CLOSURE) OBJ_RELEASE(ZEND_CLOSURE_OBJECT(x->func));
	EG(vm_stack_top) = (zval *) x;
	execute_data = p;
	if (UNEXPECTED(EG(exception))) { zend_rethrow_exception(p); opline = p->opline; return; }
	opline = p->opline + 1;
}
COM void r_ret_k(const zend_op *o, const zval *k, u h) { NORMAL(); if (d) ZVAL_COPY(d, k); sale(); }
COM void r_ret_t(const zend_op *o, u a, u h) { zval *v = V(a); if (UNEXPECTED(Z_ISREF_P(v))) { opline = o; MAN_D(h); return; } NORMAL(); if (d) ZVAL_COPY_VALUE(d, v); else zval_ptr_dtor_nogc(v); sale(); }
COM void r_ret_cv(const zend_op *o, u a, u h) {
	zval *v = V(a); if (UNEXPECTED(Z_TYPE_P(v) == IS_UNDEF)) { opline = o; MAN_D(h); return; }
	NORMAL();
	if (d) {
		if (!Z_REFCOUNTED_P(v)) ZVAL_COPY_VALUE(d, v);
		else if (Z_ISREF_P(v)) ZVAL_COPY_DEREF(d, v);
		else { zend_refcounted *q = Z_COUNTED_P(v); ZVAL_COPY_VALUE(d, v); if (GC_MAY_LEAK(q)) gc_possible_root(q); ZVAL_NULL(v); } /* la variable va a destruirse: se traspasa */
	}
	sale();
}

/* ---- propiedades ---- */
AI zend_object *objeto(u ob) { zval *p = ob ? V(ob) : &X->This; if (ob) ZVAL_DEREF(p); return EXPECTED(Z_TYPE_P(p) == IS_OBJECT) ? Z_OBJ_P(p) : NULL; }
COM int r_obj_this(u c, u r) { zval *e = prop(Z_OBJ(X->This), c); if (UNEXPECTED(!e)) return 0; ZVAL_COPY_DEREF(V(r), e); return 1; }
COM int r_obj_cv(u ob, u c, u r) { zend_object *o = objeto(ob); zval *e; if (UNEXPECTED(!o) || UNEXPECTED(!(e = prop(o, c)))) return 0; ZVAL_COPY_DEREF(V(r), e); return 1; }
#define TEMPORAL(ob, falla) zval *p = V(ob), *e; zend_object *o; if (UNEXPECTED(Z_TYPE_P(p) != IS_OBJECT) || UNEXPECTED(!compartido((zend_refcounted *) (o = Z_OBJ_P(p)))) || UNEXPECTED(!(e = prop(o, c)))) return falla
COM int r_obj_t(u ob, u c, u r) { TEMPORAL(ob, 0); ZVAL_COPY_DEREF(V(r), e); GC_DELREF(o); return 1; }
AI int hay(const zval *p, int vacio) { if (Z_ISREF_P(p)) p = Z_REFVAL_P(p); if (!vacio) return Z_TYPE_P(p) > IS_NULL; if (Z_TYPE_P(p) <= IS_FALSE) return 1; int r = verdad(p); return r < 0 ? -1 : !r; }
COM int r_iobj(u ob, u c, int vacio) { zend_object *o = objeto(ob); zval *e; if (UNEXPECTED(!o) || UNEXPECTED(!(e = prop(o, c)))) return -1; return hay(e, vacio); }
COM int r_iobj_t(u ob, u c, int vacio) { TEMPORAL(ob, -1); int r = hay(e, vacio); if (r >= 0) { GC_DELREF(o); } return r; }
AI zval *prop_w(u ob, u c, const zval *v) {
	zend_object *o = objeto(ob); zval *e; if (UNEXPECTED(!o) || UNEXPECTED(!(e = prop(o, c))) || UNEXPECTED(!soltable(e))) return NULL;
	zend_property_info *pi = CACHE(c + 16);
	return (!pi || (!(pi->flags & (ZEND_ACC_READONLY | ZEND_ACC_PPP_SET_MASK)) && EXPECTED(ZEND_TYPE_CONTAINS_CODE(pi->type, Z_TYPE_P(v))))) ? e : NULL;
}
COM int r_aobj_k(u ob, u c, const zval *v) { zval *e = prop_w(ob, c, v); if (UNEXPECTED(!e)) return 0; zval g; ZVAL_COPY_VALUE(&g, e); ZVAL_COPY(e, v); suelta(&g); return 1; }
COM int r_aobj_cv(u ob, u c, u vv) { zval *v = V(vv); ZVAL_DEREF(v); if (UNEXPECTED(Z_TYPE_P(v) == IS_UNDEF)) return 0; zval *e = prop_w(ob, c, v); if (UNEXPECTED(!e)) return 0; zval g; ZVAL_COPY_VALUE(&g, e); ZVAL_COPY(e, v); suelta(&g); return 1; }
COM int r_aobj_t(u ob, u c, u vv) { zval *v = V(vv); if (UNEXPECTED(Z_ISREF_P(v))) return 0; zval *e = prop_w(ob, c, v); if (UNEXPECTED(!e)) return 0; zval g; ZVAL_COPY_VALUE(&g, e); ZVAL_COPY_VALUE(e, v); suelta(&g); return 1; }

/* ---- tablas ---- */
AI zval *busca_ent(HashTable *h, zend_long n) {
	if (EXPECTED(HT_IS_PACKED(h))) { if (EXPECTED((zend_ulong) n < h->nNumUsed)) { zval *z = h->arPacked + n; return Z_TYPE_P(z) == IS_UNDEF ? NULL : z; } return NULL; }
	return _zend_hash_index_find(h, n);
}
/* Clave: s texto literal, l entero literal, v variable, t temporal. Devuelve 0 si la clave no es texto ni entero. */
AI int busca(HashTable *h, char mk, const zval *ks, zend_long kl, zval **e) {
	if (mk == 's') { *e = zend_hash_find_known_hash(h, Z_STR_P(ks)); return 1; }
	if (mk == 'l') { *e = busca_ent(h, kl); return 1; }
	if (Z_ISREF_P(ks)) ks = Z_REFVAL_P(ks);
	if (EXPECTED(Z_TYPE_P(ks) == IS_STRING)) { zend_ulong n; *e = ZEND_HANDLE_NUMERIC(Z_STR_P(ks), n) ? zend_hash_index_find(h, n) : zend_hash_find(h, Z_STR_P(ks)); return 1; }
	if (EXPECTED(Z_TYPE_P(ks) == IS_LONG)) { *e = busca_ent(h, Z_LVAL_P(ks)); return 1; }
	return 0;
}
AI int dim(char op, char mc, zval *c, char mk, const zval *ks, zend_long kl, u r) {
	const int falla = op == 'i' || op == 'v' ? -1 : 0; zval *e, t; int s = 1;
	if (mc == 'c' && Z_ISREF_P(c)) c = Z_REFVAL_P(c);
	if (UNEXPECTED(Z_TYPE_P(c) != IS_ARRAY) || (mc == 't' && UNEXPECTED(!soltable(c)))) return falla;
	if (mk == 't' && UNEXPECTED(Z_ISREF_P(ks))) return falla;
	if (UNEXPECTED(!busca(Z_ARRVAL_P(c), mk, ks, kl, &e))) return falla;
	if (op == 'i') s = e && hay(e, 0);
	else if (op == 'v') { s = e ? hay(e, 1) : 1; if (s < 0) return -1; }
	else if (EXPECTED(e)) ZVAL_COPY_DEREF(&t, e);
	else if (op == 's') ZVAL_NULL(&t);
	else return 0;
	if (mk == 't') suelta((zval *) ks);
	if (mc == 't') suelta(c);
	if (op == 'r' || op == 's') ZVAL_COPY_VALUE(V(r), &t);   /* al final: el resultado puede ocupar el sitio de un operando */
	return s;
}
#define Cc(a) V(a)
#define Ct(a) V(a)
#define Ck(a) a
#define Ks(b) b, 0
#define Kl(b) NULL, b
#define Kv(b) V(b), 0
#define Kt(b) V(b), 0
#define DEF(o, c, tc, k, tk) COM int r_dim_##o##c##k(tc a, tk b, u r) { return dim(#o[0], #c[0], C##c(a), #k[0], K##k(b), r); }
TODAS_DIM(DEF)
/* Asignar en un array: solo si no esta compartido, la clave ya existe, el elemento no es referencia y soltar el valor viejo no puede ejecutar PHP ni toca el recolector.
   Lo demas (insertar, separar, referencias, destructores, avisos) lo hace Zend. Como Zend: primero se escribe y despues se suelta el valor viejo. */
AI int adim(zval *c, char mk, const zval *ks, zend_long kl, char vt, zval *v) {
	zval *e, g;
	ZVAL_DEREF(c);
	if (UNEXPECTED(Z_TYPE_P(c) != IS_ARRAY) || UNEXPECTED(GC_REFCOUNT(Z_ARRVAL_P(c)) != 1)) return 0;
	if (vt == 'c') { ZVAL_DEREF(v); if (UNEXPECTED(Z_TYPE_P(v) == IS_UNDEF)) return 0; }
	else if (vt == 't' && UNEXPECTED(Z_ISREF_P(v))) return 0;
	if (mk == 't' && UNEXPECTED(Z_ISREF_P(ks))) return 0;
	if (UNEXPECTED(!busca(Z_ARRVAL_P(c), mk, ks, kl, &e)) || !e || UNEXPECTED(Z_TYPE_P(e) == IS_INDIRECT) || UNEXPECTED(!soltable(e))) return 0;
	ZVAL_COPY_VALUE(&g, e);
	if (vt == 't') ZVAL_COPY_VALUE(e, v); else ZVAL_COPY(e, v);
	suelta(&g);
	if (mk == 't') suelta((zval *) ks);
	return 1;
}
#define Ak(c) 'k', (zval *) c
#define Ac(c) 'c', V(c)
#define At(c) 't', V(c)
#define DEFA(k, tk, vv, tv) COM int r_adim_##k##vv(u a, tk b, tv c) { return adim(V(a), #k[0], K##k(b), A##vv(c)); }
TODAS_ADIM(DEFA)
COM int r_free(u a) { zval *p = V(a); if (UNEXPECTED(!soltable(p))) return 0; suelta(p); return 1; }
COM int r_count(u a, u r) { zval *p = V(a); ZVAL_DEREF(p); if (UNEXPECTED(Z_TYPE_P(p) != IS_ARRAY)) return 0; ZVAL_LONG(V(r), zend_hash_num_elements(Z_ARRVAL_P(p))); return 1; }
COM int r_fer_cv(u a, u r) { zval *p = V(a); ZVAL_DEREF(p); if (UNEXPECTED(Z_TYPE_P(p) != IS_ARRAY)) return 0; ZVAL_COPY(V(r), p); Z_FE_POS_P(V(r)) = 0; return 1; }
/* Siguiente elemento de un foreach: 1 hay, 0 se acabo, -1 que lo haga Zend. */
AI int fe(u aa, u vv, int cv, u kk, int con) {
	zval *a = V(aa), *v, *d = V(vv); if (UNEXPECTED(Z_TYPE_P(a) != IS_ARRAY) || (cv && UNEXPECTED(!soltable(d)))) return -1;
	HashTable *h = Z_ARRVAL_P(a); uint32_t pos = Z_FE_POS_P(a), fin = h->nNumUsed;
	if (HT_IS_PACKED(h)) {
		for (;; pos++) { if (pos >= fin) return 0; v = h->arPacked + pos; if (EXPECTED(Z_TYPE_P(v) != IS_UNDEF)) break; }
		if (con) ZVAL_LONG(V(kk), pos);
	} else {
		Bucket *q; for (;; pos++) { if (pos >= fin) return 0; q = h->arData + pos; v = &q->val; if (EXPECTED(Z_TYPE_P(v) != IS_UNDEF)) break; }
		if (con) { if (!q->key) ZVAL_LONG(V(kk), q->h); else ZVAL_STR_COPY(V(kk), q->key); }
	}
	Z_FE_POS_P(a) = pos + 1;
	if (cv) { zval g; ZVAL_COPY_VALUE(&g, d); ZVAL_COPY_DEREF(d, v); suelta(&g); } else ZVAL_COPY(d, v);
	return 1;
}
COM int r_fe(u a, u v) { return fe(a, v, 1, 0, 0); }
COM int r_fek(u a, u v, u k) { return fe(a, v, 1, k, 1); }
COM int r_fet(u a, u v) { return fe(a, v, 0, 0, 0); }
COM int r_fekt(u a, u v, u k) { return fe(a, v, 0, k, 1); }
COM int r_ccl(zend_class_entry *ce, u c, u r) { void **s = &CACHE(c); if (UNEXPECTED(!ce) || UNEXPECTED(s[0] != ce)) return 0; ZVAL_COPY_OR_DUP(V(r), (zval *) s[1]); return 1; }

/* ---- version en registros ---- */
OCULTO uint32_t aborta; OCULTO uintptr_t fin_pila;
OCULTO zval NULO = { .u1.type_info = IS_NULL };
/* El elemento k de una tabla o la letra k de un texto; NULL si no esta. */
COM zval *r_elem(zval *z, zend_long k) {
	static zval letra[256]; z = DER(z); if (EXPECTED(Z_TYPE_P(z) == IS_ARRAY)) return busca_ent(Z_ARRVAL_P(z), k);
	if (Z_TYPE_P(z) != IS_STRING) return NULL; if (k < 0) k += Z_STRLEN_P(z); if (UNEXPECTED((zend_ulong) k >= Z_STRLEN_P(z))) return NULL;
	uint8_t c = Z_STRVAL_P(z)[k]; ZVAL_CHAR(&letra[c], c); return &letra[c];
}
COM int r_verdad_z(const zval *p) { return verdad(p); }
COM void r_tira(zval *g, int raiz) { zend_refcounted *q = Z_COUNTED_P(g); if (!GC_DELREF(q)) rc_dtor_func(q); else if (raiz) gc_check_possible_root(q); }
/* z ya sin referencia. Si la tabla es de otros tambien, se copia antes, como hace PHP. */
COM zval *r_elem_w(zval *z, zend_long k) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return NULL;
	zval *e = busca_ent(Z_ARRVAL_P(z), k); if (UNEXPECTED(!e) || UNEXPECTED(Z_ISREF_P(e))) return NULL;
	SEPARATE_ARRAY(z); return busca_ent(Z_ARRVAL_P(z), k);
}
COM int r_pon(zval *z, zend_long k, zval *v) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0;
	zval *e = busca_ent(Z_ARRVAL_P(z), k); if (e && UNEXPECTED(Z_REFCOUNTED_P(e))) return 0;
	SEPARATE_ARRAY(z);
	if (e) { e = busca_ent(Z_ARRVAL_P(z), k); ZVAL_COPY_VALUE(e, v); return 1; }
	return zend_hash_index_add_new(Z_ARRVAL_P(z), k, v) != NULL;
}
COM int r_anade(zval *z, zval *v) { if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0; SEPARATE_ARRAY(z); return zend_hash_next_index_insert(Z_ARRVAL_P(z), v) != NULL; }
/* Lo mismo con una clave de texto fija. */
COM zval *r_elem_s(zval *z, const zval *k) { return EXPECTED(Z_TYPE_P(z) == IS_ARRAY) ? zend_hash_find_known_hash(Z_ARRVAL_P(z), Z_STR_P(k)) : NULL; }
COM zval *r_elem_ws(zval *z, const zval *k) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return NULL;
	zval *e = zend_hash_find_known_hash(Z_ARRVAL_P(z), Z_STR_P(k)); if (UNEXPECTED(!e) || UNEXPECTED(Z_ISREF_P(e))) return NULL;
	if (EXPECTED(GC_REFCOUNT(Z_ARRVAL_P(z)) == 1)) return e;
	SEPARATE_ARRAY(z); return zend_hash_find_known_hash(Z_ARRVAL_P(z), Z_STR_P(k));
}
COM int r_pon_s(zval *z, const zval *k, zval *v) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0;
	zval *e = zend_hash_find_known_hash(Z_ARRVAL_P(z), Z_STR_P(k)); if (e && UNEXPECTED(Z_REFCOUNTED_P(e))) return 0;
	if (UNEXPECTED(GC_REFCOUNT(Z_ARRVAL_P(z)) != 1)) { SEPARATE_ARRAY(z); e = e ? zend_hash_find_known_hash(Z_ARRVAL_P(z), Z_STR_P(k)) : NULL; }
	if (e) { ZVAL_COPY_VALUE(e, v); return 1; }
	return zend_hash_add_new(Z_ARRVAL_P(z), Z_STR_P(k), v) != NULL;
}
/* Y con una clave que puede ser entera o de texto («7» es la clave 7, como en PHP). */
AI zval *busca_z(HashTable *h, const zval *k) { zval *e = NULL; busca(h, 'v', k, 0, &e); return e; }
COM zval *r_elem_z(zval *z, const zval *k) { return EXPECTED(Z_TYPE_P(z) == IS_ARRAY) ? busca_z(Z_ARRVAL_P(z), k) : NULL; }
COM zval *r_elem_wz(zval *z, const zval *k) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return NULL;
	zval *e = busca_z(Z_ARRVAL_P(z), k); if (UNEXPECTED(!e) || UNEXPECTED(Z_ISREF_P(e))) return NULL;
	if (EXPECTED(GC_REFCOUNT(Z_ARRVAL_P(z)) == 1)) return e;
	SEPARATE_ARRAY(z); return busca_z(Z_ARRVAL_P(z), k);
}
COM int r_pon_z(zval *z, const zval *k, zval *v) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0;
	zval *e = busca_z(Z_ARRVAL_P(z), k); if (e && UNEXPECTED(Z_REFCOUNTED_P(e))) return 0;
	if (UNEXPECTED(GC_REFCOUNT(Z_ARRVAL_P(z)) != 1)) { SEPARATE_ARRAY(z); e = e ? busca_z(Z_ARRVAL_P(z), k) : NULL; }
	if (e) { ZVAL_COPY_VALUE(e, v); return 1; }
	zend_ulong n = 0; if (Z_TYPE_P(k) == IS_LONG) n = Z_LVAL_P(k); else if (!ZEND_HANDLE_NUMERIC(Z_STR_P(k), n)) return zend_hash_add_new(Z_ARRVAL_P(z), Z_STR_P(k), v) != NULL;
	return zend_hash_index_add_new(Z_ARRVAL_P(z), n, v) != NULL;
}
#define METE(busca1, busca2, nuevo) \
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0; \
	HashTable *h = Z_ARRVAL_P(z); zval *e = busca1; if (e && (UNEXPECTED(Z_ISREF_P(e)) || UNEXPECTED(Z_TYPE_P(e) == IS_INDIRECT) || (solo && Z_REFCOUNTED_P(e) && Z_TYPE_P(e) != IS_STRING))) return 0; \
	if (UNEXPECTED(GC_REFCOUNT(h) != 1)) { SEPARATE_ARRAY(z); h = Z_ARRVAL_P(z); if (e) e = busca2; } \
	if (e) { ZVAL_COPY_VALUE(g, e); ZVAL_COPY_VALUE(e, n); return 1; } ZVAL_UNDEF(g); return (nuevo) != NULL
COM int r_mete(zval *z, zend_long k, zval *n, zval *g, int solo) { METE(busca_ent(h, k), busca_ent(h, k), zend_hash_index_add_new(h, k, n)); }
COM int r_mete_s(zval *z, const zval *k, zval *n, zval *g, int solo) { METE(zend_hash_find_known_hash(h, Z_STR_P(k)), zend_hash_find_known_hash(h, Z_STR_P(k)), zend_hash_add_new(h, Z_STR_P(k), n)); }
COM int r_mete_z(zval *z, const zval *k, zval *n, zval *g, int solo) {
	zend_ulong x = 0; int ent = Z_TYPE_P(k) == IS_LONG ? (x = Z_LVAL_P(k), 1) : ZEND_HANDLE_NUMERIC(Z_STR_P(k), x);
	METE(ent ? busca_ent(h, x) : zend_hash_find(h, Z_STR_P(k)), ent ? busca_ent(h, x) : zend_hash_find(h, Z_STR_P(k)), ent ? zend_hash_index_add_new(h, x, n) : zend_hash_add_new(h, Z_STR_P(k), n));
}
COM int r_salto(const zval *z, const zval *t, int que) {
	ZVAL_DEREF(z); zval *j;
	if (Z_TYPE_P(z) == IS_LONG && que != 1) j = zend_hash_index_find(Z_ARRVAL_P(t), Z_LVAL_P(z));
	else if (Z_TYPE_P(z) == IS_STRING && que != 0) j = zend_hash_find(Z_ARRVAL_P(t), Z_STR_P(z));
	else return Z_TYPE_P(z) == IS_UNDEF ? -1 : que == 2 ? 0 : 1;
	return j ? (int) Z_LVAL_P(j) : 0;
}
#define CLAVE(si_no) zend_ulong x = 0; int ent; if (Z_TYPE_P(k) == IS_LONG) { x = Z_LVAL_P(k); ent = 1; } else if (EXPECTED(Z_TYPE_P(k) == IS_STRING)) ent = ZEND_HANDLE_NUMERIC(Z_STR_P(k), x); else return si_no
COM int r_borra(zval *z, const zval *k, zval *g, int solo) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return 0; CLAVE(0);
	HashTable *h = Z_ARRVAL_P(z); zval *e = ent ? zend_hash_index_find(h, x) : zend_hash_find(h, Z_STR_P(k)); ZVAL_UNDEF(g);
	if (!e) { SEPARATE_ARRAY(z); return 1; }
	if (UNEXPECTED(Z_TYPE_P(e) == IS_INDIRECT) || UNEXPECTED(Z_ISREF_P(e)) || (solo && Z_REFCOUNTED_P(e) && Z_TYPE_P(e) != IS_STRING)) return 0;
	if (UNEXPECTED(GC_REFCOUNT(h) != 1)) { SEPARATE_ARRAY(z); h = Z_ARRVAL_P(z); e = ent ? zend_hash_index_find(h, x) : zend_hash_find(h, Z_STR_P(k)); }
	ZVAL_COPY_VALUE(g, e); ZVAL_NULL(e); if (ent) zend_hash_index_del(h, x); else zend_hash_del(h, Z_STR_P(k)); return 1;
}
COM int r_hay(const zval *z, const zval *k) {
	ZVAL_DEREF(z); ZVAL_DEREF(k); if (UNEXPECTED(Z_TYPE_P(z) != IS_ARRAY)) return -1; CLAVE(-1);
	zval *e = ent ? zend_hash_index_find(Z_ARRVAL_P(z), x) : zend_hash_find(Z_ARRVAL_P(z), Z_STR_P(k)); return e ? UNEXPECTED(Z_TYPE_P(e) == IS_INDIRECT) ? -1 : 1 : 0;
}
/* "$a,$b": los trozos, juntos de una vez. */
COM void r_cuerda(zval *r, const tro **t, int n) {
	size_t l = 0; for (int i = 0; i < n; i++) l += t[i]->n; zend_string *s = zend_string_alloc(l, 0); char *p = ZSTR_VAL(s);
	for (int i = 0; i < n; i++) { memcpy(p, t[i]->p, t[i]->n); p += t[i]->n; } *p = 0; ZVAL_NEW_STR(r, s);
}
/* $z .= texto. Cuando el texto de $z es solo suyo se alarga en su sitio, y si cabe en lo ya reservado no hay que pedir memoria. */
COM int r_pega(zval *z, const char *p, size_t n) {
	if (UNEXPECTED(Z_TYPE_P(z) != IS_STRING)) return 0;
	zend_string *s = Z_STR_P(z); size_t l = ZSTR_LEN(s);
	if (UNEXPECTED(p == ZSTR_VAL(s)) || UNEXPECTED(n > ZSTR_MAX_LEN - l)) return 0;
	if (UNEXPECTED(!Z_REFCOUNTED_P(z)) || UNEXPECTED(GC_REFCOUNT(s) != 1) || UNEXPECTED(GC_FLAGS(s) & (GC_IMMUTABLE | GC_PERSISTENT))) {   /* de otros tambien, o fijo: uno nuevo */
		zend_string *d = zend_string_alloc(l + n, 0); memcpy(ZSTR_VAL(d), ZSTR_VAL(s), l); memcpy(ZSTR_VAL(d) + l, p, n); ZSTR_VAL(d)[l + n] = 0; zval_ptr_dtor_str(z); ZVAL_NEW_STR(z, d); return 1;
	}
	if (ZEND_MM_ALIGNED_SIZE(_ZSTR_STRUCT_SIZE(l + n)) == ZEND_MM_ALIGNED_SIZE(_ZSTR_STRUCT_SIZE(l))) { ZSTR_LEN(s) = l + n; zend_string_forget_hash_val(s); } else { s = zend_string_extend(s, l + n, 0); Z_STR_P(z) = s; }
	memcpy(ZSTR_VAL(s) + l, p, n); ZSTR_VAL(s)[l + n] = 0; return 1;
}
/* r = a . b. ta y tb: los temporales de los que salen a y b, que se gastan aqui (r puede ser el mismo hueco), o NULL. */
COM int r_une(zval *r, zval *ta, zval *tb, const tro *a, const tro *b) {
	zval ga, gb; ZVAL_UNDEF(&ga); ZVAL_UNDEF(&gb); if (UNEXPECTED(b->n > ZSTR_MAX_LEN - a->n)) return 0;
	if (ta) ZVAL_COPY_VALUE(&ga, ta); if (tb) ZVAL_COPY_VALUE(&gb, tb);
	if (ta && EXPECTED(r_pega(&ga, b->p, b->n))) { ZVAL_COPY_VALUE(r, &ga); }
	else { zend_string *s = zend_string_alloc(a->n + b->n, 0); memcpy(ZSTR_VAL(s), a->p, a->n); memcpy(ZSTR_VAL(s) + a->n, b->p, b->n); ZSTR_VAL(s)[a->n + b->n] = 0; ZVAL_NEW_STR(r, s); zval_ptr_dtor_nogc(&ga); }
	zval_ptr_dtor_nogc(&gb); return 1;
}
