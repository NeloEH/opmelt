/* Detector de cuellos de botella (opmelt.detecta=<archivo>): en que se va el tiempo de cualquier aplicacion PHP. */
#ifndef DETECTA_H
#define DETECTA_H
#include <stdbool.h>
bool detecta_inicia(int descriptor, const char *periodo_us, const char *limite_mb);
void detecta_envuelve(void);
void detecta_activa(void);
void detecta_ruta(void);
void detecta_vuelca(void);
bool detecta_encendida(void);
void detecta_para(void);
#endif
