/* Contrato entre la extension y la biblioteca generada por el recompilador. */
#ifndef NATIVO_H
#define NATIVO_H
#include <stdint.h>
#define NATIVO_ABI 4
typedef struct { uint64_t h1, h2; const uint32_t *entradas; void *const *puertas; uint32_t n; uint32_t id; } nativo_fn;
typedef struct {
	uint32_t abi, n_fn, n_man;
	const nativo_fn *fn;        /* ordenadas por h1,h2 */
	const uint32_t *man_idx;    /* indices de manejadores de Zend que usa */
	void **man;                 /* se rellena al cargar */
	uint64_t *cuenta;           /* entradas por funcion, o NULL */
	char php[32];
} nativo_lib;
#endif
