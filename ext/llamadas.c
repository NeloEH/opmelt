/* Cache de llamadas por nombre (experimento, opmelt.llamadas=1): call_user_func() y call_user_func_array() con el nombre de una funcion global.
   Zend resuelve el nombre en cada llamada (zend_is_callable_ex). Para un nombre sin «\» delante ni «::», su primer paso es zend_fetch_function(nombre)
   tal cual y, si la encuentra, la usa sin mas comprobaciones: aqui se guarda ese resultado positivo, solo dentro de la peticion y solo para cadenas
   internadas (unicas por contenido y vivas toda la peticion). Todo lo demas (arrays, closures, objetos, «Clase::metodo», nombres no encontrados,
   referencias, variables sin definir) vuelve al manejador de Zend sin tocar nada. La memoria de la cache no es de Zend: memory_get_usage() no cambia. */
#ifdef HAVE_CONFIG_H
# include "config.h"
#endif
#include "php.h"
#include "zend_execute.h"
#include "zend_vm.h"
#include "llamadas.h"

#define NCACHE 2048
typedef struct { const zend_string *nombre; zend_function *f; uint32_t epoca; } entrada;
static entrada cache[NCACHE];
static uint32_t epoca = 1;
static bool encendida;
unsigned long llamadas_aciertos, llamadas_nuevas, llamadas_a_zend;

static int init_user_call(zend_execute_data *execute_data) {
	const zend_op *opline = EX(opline); zval *z;
	if (opline->op2_type == IS_CONST) z = RT_CONSTANT(opline, opline->op2);
	else z = EX_VAR(opline->op2.var);   /* TMP, VAR o CV; una CV sin definir es IS_UNDEF y va a Zend (que avisa) */
	if (Z_TYPE_P(z) != IS_STRING || !ZSTR_IS_INTERNED(Z_STR_P(z))) { llamadas_a_zend++; return ZEND_USER_OPCODE_DISPATCH; }
	zend_string *n = Z_STR_P(z);
	uint32_t j = (uint32_t) (((uintptr_t) n >> 3) * 0x9E3779B1u) % NCACHE; entrada *e = &cache[j];
	zend_function *f;
	if (e->epoca == epoca && e->nombre == n) { f = e->f; llamadas_aciertos++; }
	else {
		if (ZSTR_LEN(n) == 0 || ZSTR_VAL(n)[0] == '\\') { llamadas_a_zend++; return ZEND_USER_OPCODE_DISPATCH; }
		f = zend_fetch_function(n);   /* lo mismo que hace Zend primero (tambien prepara su cache de ejecucion) */
		if (!f) { llamadas_a_zend++; return ZEND_USER_OPCODE_DISPATCH; }   /* Zend repetira la busqueda y seguira por su camino */
		e->nombre = n; e->f = f; e->epoca = epoca; llamadas_nuevas++;
	}
	/* Desde aqui, lo que hace Zend con un nombre de funcion encontrado: sin objeto, sin ambito llamado, sin closure */
	if (opline->op2_type & (IS_TMP_VAR | IS_VAR)) zval_ptr_dtor_nogc(z);   /* FREE_OP2: una cadena internada no se libera */
	if (EXPECTED(f->type == ZEND_USER_FUNCTION) && UNEXPECTED(!RUN_TIME_CACHE(&f->op_array))) zend_init_func_run_time_cache(&f->op_array);
	zend_execute_data *call = zend_vm_stack_push_call_frame(ZEND_CALL_NESTED_FUNCTION | ZEND_CALL_DYNAMIC, f, opline->extended_value, NULL);
	call->prev_execute_data = EX(call); EX(call) = call;
	EX(opline) = opline + 1;
	return ZEND_USER_OPCODE_CONTINUE;
}
/* Al arrancar, antes de compilar ningun script: los opcodes INIT_USER_CALL nuevos pasan por aqui. */
bool llamadas_inicia(void) {
	if (zend_get_user_opcode_handler(ZEND_INIT_USER_CALL)) return false;   /* otra extension ya lo usa: no se pisa */
	encendida = zend_set_user_opcode_handler(ZEND_INIT_USER_CALL, init_user_call) == SUCCESS;
	return encendida;
}
bool llamadas_encendida(void) { return encendida; }
/* Cada peticion empieza con la cache vacia: las funciones declaradas en una peticion desaparecen al acabar. */
void llamadas_peticion(void) { if (encendida && !++epoca) { memset(cache, 0, sizeof cache); epoca = 1; } }
