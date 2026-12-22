/* Muestreo de CPU por instruccion PHP (diagnostico). */
#ifndef MUESTRA_H
#define MUESTRA_H
int muestra_inicia(const char *ruta, const char *periodo_us);
void muestra_activa(void);
void muestra_vuelca(void);
int muestra_encendida(void);
void muestra_para(void);
#endif
