# Cambios

## 0.2.0 — 17-12-2026
- Primera configuración que gasta menos procesador que PHP en páginas reales: 0,93 y 0,95 en dos mediciones (control PHP contra PHP: 0,99 y 1,02). En páginas ajenas al ajuste, 0,93. La ganancia es del motor ajustado y de las páginas de memoria de 2 MB, no del código nativo.
- `docker/motor.sh`: compila PHP 8.5.13 ajustado con el uso real de los sitios (PGO), sin código reubicable y optimizado en conjunto (LTO). Se usa con `MOTOR=<nombre> docker/sirve.sh nativo`.
- Extensión: pasa a páginas de 2 MB la memoria compartida de OPcache y el código de PHP, sin cambiar la configuración del sistema. Funciona sin biblioteca nativa. Se apaga con `NATIVO_PAGINAS=4k`.
- Extensión, corregido tras la revisión del código: archivos heredados en cada recarga de FPM, memoria no devuelta si falla el cambio de página, arranque sin memoria compartida y JIT en «off», que un programa podía encender después.
- `recomp/genera-pgo.sh`: incrusta las rutinas de apoyo. Con 66 funciones el código nativo queda igual que PHP (0,995); con 282 sin incrustar gastaba un 7 % más.
- Probado y descartado: unir funciones cortas con quien las llama. No ahorra en las páginas (1,065 frente a 1,058 en la simulación de la búsqueda de WordPress).
- `pruebas/repite.py`: medición con reinicios, control e intervalo del 95 %. `pruebas/simula-varios.py` y `difiere.py`: comparación repetible en un procesador simulado. `pruebas/llamadas.php`: 132 casos de llamadas cortas.
- `FINDINGS.md`: todas las mediciones, también lo que no funcionó.
- Pruebas oficiales de PHP: 0 fallos nuevos con el motor ajustado, con código nativo y con los dos juntos.

## 0.1.4 — 17-12-2026
- README: presentación y créditos actualizados.
- Pruebas: los casos de la revisión del código pasan a `pruebas/revision.php`.

## 0.1.3 — 16-12-2026
- Docker: el proyecto se llama `opmelt` en las instalaciones nuevas. Las anteriores conservan su nombre y sus datos con `COMPOSE_PROJECT_NAME` en un `.env` local.
- README: las órdenes usan `docker compose exec taller`, que no depende del nombre.

## 0.1.2 — 16-12-2026
- El proyecto pasa a llamarse **Opmelt** (de «opcodes» y «melt», fundir). El repositorio será `opmelt`.
- La extensión sigue llamándose `nativo`; la carpeta y los nombres de Docker no cambian.
- README: créditos.

## 0.1.1 — 16-12-2026
- `docker/todo.sh`: instalación completa desde cero, probada en un Docker limpio (25 de 25 páginas iguales, 99,79 % nativo).
- Licencia MIT, con los avisos de PHP y Zend para las partes derivadas. Presentación en inglés.
- Imagen fijada a PHP 8.5.13.

## 0.1.0 — 16-12-2026
- Primera versión: extensión `nativo`, recompilador en Rust y rutinas de apoyo en C para PHP 8.5.13 NTS.
- Drupal 11.5 y WordPress 7.2 completos convertidos: 64.734 funciones, 0 archivos de los sitios modificados.
- Corregido (hallado en la revisión del código): doble liberación de un mismo objeto en comparaciones; excepción lanzada por el recolector durante una asignación.
- Corregido (pruebas oficiales): máscara de tipos de RECV fuera de la huella; aviso de NAN convertido a booleano.
- Corregido: salto a una etiqueta inexistente tras NEW cuando no le sigue DO_FCALL.
- Pruebas oficiales de PHP: 14.535 superadas con y sin nativo, 0 fallos nuevos.
- Velocidad en páginas: completa 14-27 % más lenta que PHP; con 283 funciones seleccionadas, 1-14 % (ruido de hasta 9 %). Bucles de cálculo: 0,46×.
