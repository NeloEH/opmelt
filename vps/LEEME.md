# Medir Opmelt en un VPS

En el portátil de desarrollo (WSL 2) no hay contadores de hardware y el ruido es de ±2-3 %. Esta carpeta lleva el proyecto a un Linux x86-64 y repite allí las mediciones, en el mismo orden y con los mismos criterios.

1. En el equipo de desarrollo: `bash vps/empaqueta.sh`. Crea `opmelt-vps-<fecha>.tar.gz` con el proyecto tal como está y `vps/MANIFIESTO` (revisión, cambios sin commit y suma SHA-256 de cada archivo).
2. En el VPS (Docker con compose; mejor 8 procesadores o más y 16 GB): descomprimir y ejecutar `bash vps/prepara.sh`. Comprueba la máquina, construye la imagen e instala Drupal 11.5.0 y WordPress 7.2, las versiones medidas. Solo toca los contenedores y volúmenes de este proyecto; los puertos quedan en 127.0.0.1.
3. `docker compose exec taller bash /trabajo/vps/mide.sh rapido` para ver que todo funciona (sus cifras no valen: no da veredictos), y después sin `rapido`. La pasada completa dura varias horas; mejor dentro de `tmux` o `screen`, para que no se corte si se cae la conexión. Cada paso tiene un plazo; si uno de medición falla o se pasa, se apunta y se sigue con el siguiente.
4. Devolver los resultados: `tar -czf resultados.tar.gz vps/resultados-*` y traer ese archivo. Lleva también lo que falló o se interrumpió.
Para cortar una pasada: Ctrl-C en la terminal donde corre, o `kill -TERM <pid de mide.sh>`; `ESTADO` queda en `interrumpida` y no quedan procesos sueltos. `mide.sh fallos` comprueba que el script detecta los fallos (debe acabar en `fallida: contadores igualdad igualdad-cortada tuberia terco`).
5. Parar sin borrar nada: `docker compose stop` (los volúmenes con los sitios y lo compilado se quedan; `docker compose start` los vuelve a abrir). No usar `docker compose down -v`, que borra los volúmenes.

`mide.sh` deja todo en `vps/resultados-<fecha>-<proceso>/`, una carpeta por pasada:

- `ESTADO`: `completa`, `fallida: <pasos>` o `interrumpida`; `pasos.txt`, cada paso con su resultado y su duración; `mide.log`, todo lo que se vio en pantalla.
- `MANIFIESTO` (lo empaquetado) y `binarios.txt` (sumas de la extensión, la biblioteca, la grabación y php-fpm que se midieron de verdad).

- `pmu.txt`: qué grupos de contadores se pueden usar en la máquina. Muchos VPS no los exponen; entonces se salta el paso 5. Con `perf_event_paranoid` 2 solo se cuenta el espacio de usuario (se avisa); 1 o menos cuenta también el núcleo.
- `biblioteca.txt`: la biblioteca de 68 funciones (`uso-68.txt`), en `/obra/vps68.so`, tiene 68 funciones y enlaza. Si no, las versiones de los sitios no son las medidas, y se para.
- `igualdad*.txt`: las 25 rutas, igual que PHP (si no, se para); en administración, solo se aceptan las páginas que también cambian de PHP a PHP (`admin-*.txt`). Ojo: en administración se acepta la página entera, no la diferencia concreta; una página que cambia sola podría esconder otra diferencia. Sirve para ver que se recorrió todo y que no aparecen páginas nuevas distintas, no demuestra que esas páginas sean iguales.
- `rota-calibra.txt` y `rota-latino.txt`: procesador por petición, primero PHP en los tres servidores y después PHP, la extensión y la extensión con 68 funciones rotando entre ellos.
- `contadores.txt`: instrucciones, ciclos, instrucciones por ciclo, fallos de caché, de TLB y de saltos por petición de cada variante.
- `memoria.txt` y `arranque.txt`; y los datos de cada petición en `.json`.

Lo primero que se busca: si el ~2 % de sobrecoste de la extensión sola visto en el portátil aparece también aquí, y si es trabajo (más instrucciones) o espera (las mismas instrucciones en más ciclos).

## Modos añadidos después de la primera pasada

- `mide.sh c`: diagnóstico E, C (la biblioteca cargada sin enlazar, `NATIVO_ENLAZA=no`) y L. Recompila la extensión, rehace y comprueba L y la igualdad. Resultado en `rota-c.txt`.
- `mide.sh m /trabajo/vps/resultados-<pasada completa>`: M (la misma biblioteca con `NATIVO_CFLAGS=-O3`) frente a L. Comprueba sin reconstruir que L es la de esa pasada (suma y procedencia de `binarios.txt`). Procesador (E, L, M), memoria y arranque en cuatro parejas alternadas; resumen en `memoria-m.txt` y `arranque-m.txt` (`vps/compara-m.py`).
- `mide.sh carga` (después de `m`, usa sus dos bibliotecas): P, E, L y M bajo carga con 1, 2 y 4 trabajadores y h y 2h clientes (`pruebas/carga-variantes.py`). Resultado en `carga.txt`.

Para borrar todo al acabar: `docker compose down -v --rmi all` en la carpeta del proyecto y, si Docker se instaló solo para esto, desinstalarlo y comprobar el cortafuegos contra una copia hecha antes de instalarlo.
