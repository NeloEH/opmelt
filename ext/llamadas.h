/* Cache de llamadas por nombre (experimento). */
#ifndef LLAMADAS_H
#define LLAMADAS_H
#include <stdbool.h>
extern unsigned long llamadas_aciertos, llamadas_nuevas, llamadas_a_zend;
bool llamadas_inicia(void);
bool llamadas_encendida(void);
void llamadas_peticion(void);
#endif
