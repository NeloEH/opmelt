# Cambios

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
