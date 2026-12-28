# Cambios

## 0.3.2 — 28-12-2026
Solo arreglos. **Quien haya generado una biblioteca nativa con la 0.3.0 o la 0.3.1 debe volver a generarla con esta**: algunos programas con referencias podían dar un resultado equivocado sin avisar. La extensión sola, sin biblioteca nativa (lo normal), no está afectada.

### Fallos que estaban publicados
- **Desde la 0.3.0: funciones que devuelven por referencia** (`function &f()`). Si se usaban dentro de un bucle nativo, dos copias de una tabla podían quedarse compartiendo un elemento, y al cambiar una cambiaba la otra. En algunos casos la memoria crecía en cada vuelta.
- **En la 0.3.1:**
  - una tabla que se guardaba dentro de sí misma a través de otra referencia a ella (`$a[] = $b[0]`, siendo `$b[0]` la propia `$a`) quedaba mal hecha;
  - `foreach ($filas as [$x, $y])`, si la fila era una referencia a `$x`, leía el segundo valor de la fila equivocada;
  - con `isset($a[$i]->x)` o `empty(…)`, el objeto se quedaba retenido: su destructor no se ejecutaba a tiempo y la memoria no se soltaba;
  - al escribir en una tabla con una clave entera se calculaba una dirección fuera de ella antes de mirar si la clave cabía. No se ha visto que diera un resultado equivocado;
  - el juicio que comparten los procesos del servidor podía perder cuentas si dos escribían a la vez. No cambia resultados, solo cuándo pasa un bucle a nativo. Y si ese juicio no se podía compartir, la memoria pedida no se devolvía.

### Medido en el VPS
Frente a PHP 8.5 oficial, con márgenes del 95 %. No se midió a la vez que la 0.3.1, así que las diferencias de un 1 % entre las dos no dicen si es el arreglo o el ruido.
- **Páginas de Drupal y WordPress** (42 rotaciones, CPU frente a la extensión sola): 1,004 [1,001-1,006] tras 5 visitas y 1,005 [1,003-1,006] tras 60. Cumple la regla (margen superior ≤ 1,01) y sigue sin hacerlas más rápidas.
- **Programas corrientes** (`examen2.php`, 14): 0,888 [0,880-0,893]; con la 0.3.1, 0,877 [0,872-0,884]. Cinco mejoran mucho (0,54 a 0,83) y uno poco (0,978); **tres van más lentos que PHP** (1,090, 1,070 y 1,023) y en cinco no hay diferencia clara. El JIT de PHP es más rápido en 12.
- **Programas con cuentas propias**: 16 programas, 0,248 [0,246-0,250]; `Zend/bench.php`, 0,286 [0,284-0,288] de media por prueba y 0,277 [0,274-0,280] el programa entero; `micro_bench.php`, 0,265 [0,264-0,266] y 0,439 [0,435-0,445].
- **Memoria**: como en la 0.3.1. La biblioteca de las páginas ocupa 28,3 MB y el servidor usa un 26 % más (PSS) que con la extensión sola.

### Pruebas
- **La batería oficial de PHP, repetida**: 14.535 superadas y 8 que no, las mismas que con PHP solo, con todo convertido (21.523 funciones) y con los bucles siempre en nativo. En 168 de ellas, que encienden el JIT o la caché en archivo, Opmelt se apaga y lo avisa; esa línea se quitó antes de comparar.
- Los casos difíciles, 426 programas al azar, 136.525 cuentas y las 25 páginas en ocho pasadas: igual que PHP (en las páginas, tras igualar los valores que cambian en cada visita). Valgrind, en `revision.php`, `valores.php` y ocho programas al azar: sin accesos incorrectos y sin más memoria perdida que PHP solo.
- `revision.php` tiene cinco casos nuevos; los de los fallos que daban resultados equivocados no pasan con el generador de la 0.3.1. `filas.py` y `clases.py` escriben ahora funciones que devuelven por referencia y más casos de referencias, destructores y propiedades. `prueba.sh` compara también el código de salida.

### Correcciones a lo que se dijo de la 0.3.1
- La media de los 16 programas era 0,245; redondeada a 0,25 quedaba fuera de su propio margen.
- De los programas corrientes se dijo que nueve quedaban «entre 0,96 y 1,07». Dos de ellos iban claramente más lentos que PHP (1,071 y 1,065).
- El JIT de PHP ganaba en 20 de las 69 pruebas, no en 21, contando solo aquellas en que todo el margen le da la razón.
- La regla de memoria escrita antes de medir (no pasar del PSS de la 0.3.0) **no se cumplió**: un 27 % más frente a un 17 %. Además, la 0.3.0 no se volvió a medir en las mismas rotaciones.
- «Solo se convierten los bucles»: también algunas funciones cortas que solo hacen cuentas, y los bucles de dentro van con el de fuera. El juez estima por lo que se repite cada bucle; no compara velocidades.

## 0.3.1 — 27-12-2026
Que el código nativo deje de estorbar en páginas corrientes y sirva para más clases de programas.

### Los bucles se ganan el paso a nativo
- **De dónde salía el 4,5 % de más de la 0.3.0.** Contado con callgrind en la portada de WordPress: las instrucciones subían un 1,3 %, pero los fallos de la caché de código, un 40 %. Se convertía la función entera, con hasta cinco versiones, y se entraba en ella siempre, aunque su bucle diera dos vueltas.
- **`recomp --solo-bucles`** (nuevo; sin él se convierten funciones enteras, como en la 0.3.0): solo se convierten los bucles y todo empieza en PHP. Cada bucle lleva una cuenta: una vuelta seguida y rápida suma; entrar desde otro sitio resta 60, porque traer su código a la caché del procesador cuesta más de lo que ahorran unas pocas vueltas. A 2000 a favor pasa a nativo; a 600 en contra en un servidor web (60 000 en la consola), recupera su manejador de PHP y deja de costar.
- El veredicto es de todo el servidor: la extensión pone esos datos en memoria compartida antes de crear los procesos (`opmelt_info()['juicio_compartido']`, en bytes).

### Más cosas en nativo
- **Filas, textos, tablas y objetos sin volver a PHP** dentro de un bucle: recorrer filas con `foreach`, `[$a, $b] = $fila`, comparar con `null` o con un texto, `??`, `isset`, `empty`, `switch` y `match`, `unset($t[$k])`, `array_key_exists`, `"$a,$b"`, tablas escritas en el código y guardar cualquier valor en variables, tablas y propiedades (`$this->datos[$i] = …`). Los valores se leen donde están, sin copiarlos. Antes, casi todo eso devolvía el bucle a PHP.
- Lo que no se puede hacer en nativo se hace en PHP **sin abandonar el bucle**.
- **Se elige bucle a bucle.** Antes un bucle malo dejaba en PHP a los buenos de la misma función. Los que son sobre todo llamadas a otras funciones se dejan.
- Menos versiones de cada bucle: varias solo si es corto o casi todo cuentas; si no, una que lo admite todo.

### Medido en el VPS
CPU frente a PHP 8.5 oficial, con márgenes del 95 %. Las reglas se fijaron antes de medir.
- **Páginas de Drupal y WordPress** (42 rotaciones): 1,003 [1,001-1,005] del gasto de la extensión sola tras 5 visitas y 1,004 [1,002-1,007] tras 60. La 0.3.0 daba 1,047. Cumple la regla (margen superior ≤ 1,01), pero **no las hace más rápidas**.
- **Programas corrientes** (`examen2.php`: 14 escritos aparte, sin verlos antes de acabar): 0,877 [0,872-0,884] del tiempo de PHP; antes de este trabajo, 0,955 [0,939-0,968]. Mejoran cinco; los otros nueve quedan entre 0,96 y 1,07. **El JIT de PHP sigue siendo más rápido en 12 de los 14.**
- **Programas con cuentas propias**: 16 programas, 0,245 [0,243-0,246]; `Zend/bench.php`, 0,282 [0,280-0,284]; `micro_bench.php`, 0,263 [0,262-0,265]. Como antes.
- **Memoria: es lo que empeora.** La biblioteca de Drupal y WordPress ocupa 28,3 MB (21,6 en la 0.3.0) y el servidor usa un 27 % más de memoria (PSS, 22 MB) que con la extensión sola; con la 0.3.0 era un 17 %. El pico de cada petición no cambia.
- **El primer examen salió mal**: la versión con filas y objetos daba 0,562 donde la anterior daba 0,526, porque se elegían funciones enteras. Por eso ahora se elige bucle a bucle (0,511 [0,506-0,516]) y se escribió un segundo examen.

### Fallos encontrados antes de publicar
- Una revisión de solo lectura encontró cuatro que las pruebas al azar no habían visto: un cuelgue con dos bucles que se solapan (`continue 2`), una tabla que se guardaba dentro de sí misma (`$this->e['h'][] = $this->e`), otra que se cambiaba a través de una referencia dentro de un `foreach`, y `$a['k'] = $b` siendo `$b` la misma tabla. Corregidos; son pruebas nuevas en `revision.php`. Ninguno estaba en una versión publicada.
- La primera versión con filas y objetos generaba 329 MB de código para Drupal y WordPress. De ahí los límites de arriba.

### Pruebas
- Con el juez forzado a sí, a no, a ratos y por defecto: los casos difíciles, 246 programas al azar y, forzado a sí, 136.525 cuentas; todo igual que PHP. Sin memoria perdida entre vueltas; valgrind, sin accesos incorrectos en `valores.php`, `revision.php` y seis programas al azar, y sin más memoria perdida que PHP solo. Las 25 páginas de Drupal y WordPress, iguales en ocho pasadas. La batería oficial de PHP no se ha repetido con esta versión.
- Nuevos: `valores.php`, `filas.py` (programas al azar con filas, objetos con destructor y referencias), `visitas.sh` (cada bucle acaba donde debe en un servidor web), `tarde.sh`, `ajenos.php` (programas para mejorar), `examen.php` y `examen2.php` (programas apartados), `vps/bucles.sh`, `vps/bucles-resto.sh`, `vps/perfil.sh`, `pruebas/juicio.py`. `OPMELT_ESPIA=1` al generar cuenta por dónde se sale de cada bucle.

## 0.3.0 — 24-12-2026, completada el 25-12-2026
El 24 salieron las páginas de 2 MB; el 25 se añadieron, con el mismo número, el código nativo para bucles y el detector. `opmelt_info()['construccion']` distingue una compilación de otra.

Tres cosas, todas para cualquier programa PHP y medidas en un VPS:
- **Páginas de memoria de 2 MB** con el PHP-FPM oficial, sin recompilar nada: **un 2-4 % menos de CPU en WordPress y un 4-5 % menos en Drupal**, con los mismos resultados. Siguen apagadas por defecto.
- **Código nativo para bucles y cálculos**: en 16 programas pequeños tarda de media 0,25 de lo que tarda PHP, y en la batería de los autores de PHP (`Zend/bench.php`), 0,28 (con el JIT de PHP encendido, 0,53 y 0,78). En páginas corrientes no ayuda: en Drupal y WordPress gasta un 4,5 % más.
- **Un detector de cuellos de botella**: mira un sitio mientras se usa y dice en qué se va el tiempo, qué mirar primero y cuánto se podría ganar como mucho en cada punto. El recompilador en Rust convierte solo lo que el detector señale.

### Código nativo
- **Versión en registros** (`recomp/src/registros.rs`): las funciones con bucles, y las cortas que son casi todo cuentas, llevan una segunda versión con los números en variables de C en vez de en la memoria de PHP. Sabe de enteros, decimales, textos letra a letra, uniones de texto, tablas con claves enteras o de texto, propiedades, estáticas, constantes y llamadas a funciones o métodos que solo hacen cuentas. Si algo no es lo que se suponía (otro tipo, un desbordamiento, un aviso, una referencia), se guarda todo y sigue la versión de siempre en esa misma instrucción.
- Se usa con `recomp --solo <lista>` (lo que señala el detector) o `--registros`. Con ellas, una función con bucles que no puede ir en registros se queda en PHP, porque convertirla no la hacía más rápida (`--todas` la convierte igual). `--solo-registros` deja en PHP todo lo demás.
- Medido en el VPS (Haswell, 15 repeticiones alternadas; menos es mejor):
  - 16 programas de `pruebas/general/numeros.php`: 0,251 [0,250-0,253] frente a PHP y 0,527 [0,524-0,529] frente al JIT de PHP.
  - `Zend/bench.php`: 0,282 [0,279-0,284] y 0,777 [0,771-0,783]. `Zend/micro_bench.php`: 0,270 [0,269-0,271] y 0,924 [0,922-0,927].
  - En páginas reales estorba: con las 793 funciones de Drupal y WordPress que tienen bucles o cálculos, 1,045 [1,043-1,046] frente a la extensión sola (un 3 % más en Drupal y un 6 % en WordPress; 40 reinicios). Las páginas salen idénticas. No hay que usar una biblioteca nativa en un sitio así; el detector ya lo dice.
- Lo que no mejora: crear objetos, llenar tablas (`$a[] = …`, tablas grandes con claves de texto), leer variables globales y constantes de clase, y las plantillas que son sobre todo funciones de PHP. Ninguna prueba sale más lenta que PHP fuera del ruido; el JIT de PHP gana en 19 de las 69, sobre todo al leer y cambiar propiedades.
- Corregido: comparar dos constantes con `===` o `!==` en código nativo leía una dirección equivocada. El fallo estaba ya en las versiones publicadas; solo afecta a quien use una biblioteca nativa.
- La biblioteca se enlaza con `-nodefaultlibs`: a veces gcc la dejaba dependiendo de `libc.so` y la extensión la rechazaba.
- Diferencia conocida: si PHP se queda sin memoria (`memory_limit`) en medio de un bucle nativo, la lista de llamadas del error fatal puede enseñar un argumento con el valor que tenía antes de cambiarlo la función.
- Pruebas (`pruebas/general/`): `prueba.sh` (casos difíciles, los fallos que encontraron las revisiones y programas al azar, con y sin clases), `mide.sh` y `oficial.sh` (las baterías de los autores de PHP, sacadas de su código fuente; no se copian aquí). `vps/nativo.sh` hace la campaña entera con los criterios escritos antes. `distro-nativa.sh` prueba también esta versión con el PHP de Ubuntu y de Debian.

### Detector
- **Detector** (`opmelt.detecta=<archivo>`, apagado por defecto; `ext/detecta.c`). Cada 5 ms de CPU apunta qué se está ejecutando, y mide la espera en las funciones de PHP que hablan con fuera (base de datos, Redis y Memcached, curl, sesión, `sleep`, archivos, otros programas). No sabe nada de ninguna aplicación en concreto.
  - No guarda consultas, argumentos ni valores. De la dirección quedan el servidor, la ruta (números, correos, claves largas y lo que sigue a palabras como `reset` o `token` pasan a `#`) y los nombres de los parámetros. Un nombre corriente en la ruta (`/usuarios/alicia`) sí queda.
  - Encendido cuesta un 2 % más de CPU (1,020 [1,017-1,022] frente a la extensión sola, en el VPS; alrededor del 3 % en Drupal y del 0,7 % en WordPress; el criterio fijado antes era 1,03 como máximo) y 1,5 MB más por trabajador. El pico de PHP por página no cambia. Es para medir un rato, no para dejarlo puesto.
  - El archivo solo lo lee su dueño y deja de crecer al llegar a `opmelt.detecta_mb` (64 MB). `opmelt.detecta_us` cambia el periodo.
- **Informe** (`detector/informe.php <archivo> --es|--en`): un solo archivo PHP, sin extensiones ni dependencias. Reparte el tiempo entre CPU y espera; avisa de consultas repetidas en un bucle, clases buscadas en el disco, archivos que OPcache no guarda, recolector de memoria, bloqueos de sesión, llamadas a otros servidores y funciones caras, con su techo. `--ruta`, `--json`, `--top`, `--todas`.
- **Del informe a código nativo:** `informe.php --candidatas` da la lista de bucles de números que gastan CPU y `recomp --solo <lista>` convierte solo esas funciones. `pruebas/detecta-nativo.sh <programa.php>` hace el camino entero y comprueba que el resultado no cambia.
- **Recompilador:** nuevas operaciones en línea para cualquier programa: `%` y `/` entre variables (antes solo `%` con un literal), `<<`, `>>`, `~`, `(int)`, `(float)`, `*=`, `/=`, `%=`, `<<=`, `>>=`, `|=`, `&=`, `^=`, `+=` y `-=` con decimales, y comparar con un número literal. Antes cada una volvía a PHP: un bucle con `$i % $j` tardaba más en nativo que en PHP; ahora tarda más o menos la mitad.
- Pruebas: `aritmetica.sh` (136 525 casos límite, idénticos a PHP, con las 529 funciones en nativo); `detecta-valida.sh` (casos de resultado conocido y uno difícil: `include` y `eval()` sin parar, fibras cruzadas, generadores, destructores, excepciones y pausas, con y sin OPcache); `detecta-sitios.sh`. Las 25 rutas de Drupal y WordPress, idénticas con el detector encendido y con 20 901 funciones convertidas con el recompilador nuevo.
- `docker/instala.sh` pide Drush 13.8: una versión más nueva no se instala con la de Drupal que se mide.
- `instala/ubuntu.sh`: la simulación de «FPM se cae», que solo usa `prueba.sh`, dejaba a veces un proceso vivo y la prueba fallaba sin motivo.

### Páginas de 2 MB y lo demás
- Medido en el VPS: las páginas de 2 MB (`opmelt.paginas=2m`) con el PHP-FPM oficial y solo la extensión, en tres tandas: 0,968 [0,965-0,971], 0,981 [0,978-0,985] y 0,965 [0,962-0,968] en WordPress; 0,948 [0,944-0,952], 0,958 [0,955-0,962] y 0,957 [0,953-0,962] en Drupal.
  - Precio: 5-6 MB más de memoria por maestro de PHP-FPM; no crece por trabajador. El pico de PHP por petición no cambia.
- Medido en el VPS: el motor ajustado (PHP 8.5.13 recompilado con PGO y LTO, `docker/motor.sh`), solo, gasta un 4,7 % menos en WordPress (0,953 [0,950-0,956]) y un 6,1 % menos en Drupal (0,939 [0,933-0,944]). La memoria residente de cada trabajador baja de 91 504 KB a 89 016 KB.
- Medido en el VPS: de qué mitad de las páginas de 2 MB sale el ahorro (`vps/paginas-partes.sh` y `vps/poca-memoria.sh`; FINDINGS.md lo cuenta entero).
  - Sale de la memoria de OPcache, no del código de PHP. Solo OPcache (`opmelt.paginas=opcache`) frente al PHP oficial: 0,983 [0,981-0,985] en WordPress y 0,970 [0,966-0,973] en Drupal, el 92 % y el 73 % del ahorro de las dos juntas en la misma tanda. Solo el código (`texto`): 0,996 en los dos, una décima parte.
  - Memoria (PSS de un servidor con 4 trabajadores): código +3,3 MB, OPcache +2,9 MB, las dos +5,9 MB. Con tres pools en un maestro, +5,5 MB (por maestro, no por pool). Con tres maestros separados, +27,0 MB: cada maestro copia el código de PHP (8 MB) en memoria propia, que con el PHP oficial comparten desde el archivo. El núcleo de Ubuntu 6.8 no permite compartir esa copia.
  - Arranque: sin cambios que importen (7 ms más de CPU al arrancar; primera página un 1,5 % más lenta en WordPress y un 4,7 % en Drupal).
  - Primera pasada en frío (OPcache vacío): un 4 % más lenta con las dos, mientras OPcache pasa a páginas de 2 MB con su bloqueo tomado (dentro del criterio de 1,10).
  - Poca memoria: sin conclusión. Sin swap, casi todo lo que usa una pasada en frío no se puede liberar: con 100 MB libres el núcleo mata un proceso, con 125 MB no hay presión, igual con el PHP oficial que con Opmelt.
  - Recomendación: un solo maestro, `2m` u `opcache`; varios maestros en la misma máquina, `opcache`. Siguen apagadas por defecto.
  - Hallazgo al medir y ya corregido: cada trabajador volvía a pedir los mismos bloques de OPcache (ver el punto de los colapsos, abajo).
- **Cambio que puede romper algo:** los ajustes `opmelt.*` ya no son directivas INI registradas. Se leen igual del `php.ini`, de los archivos adicionales y de `-d` (con `cfg_get_entry`, antes de arrancar la extensión), pero `ini_get('opmelt.…')` devuelve `false` y no salen en `ini_get_all()`. Motivo: WordPress guarda `ini_get_all()` en cada petición y cada directiva registrada le sumaba unos 490 bytes al pico de memoria (5,7 KB con todas). Ahora el pico de WordPress con la extensión es el mismo que sin ella. `phpinfo()` (tabla «Ajuste (php.ini) / Valor») y `opmelt_info()` siguen mostrándolos. `php_value[opmelt.…]` o `php_admin_value[opmelt.…]` en un pool de FPM dan un aviso y el pool arranca igual; antes se aceptaban, pero tampoco hacían nada (los modos se deciden en el maestro).
- `opmelt.paginas` acepta también `texto` (solo el código de PHP en páginas de 2 MB) y `opcache` (solo la memoria de OPcache). Con `opmelt.paginas` puesto en el `php.ini` o con `-d`, aunque esté vacío, decide él solo; un valor que no entiende da un aviso y deja todo en páginas de 4 KB. Con la variable `NATIVO_PAGINAS`, `NATIVO_TEXTO` y `NATIVO_OPCACHE` siguen mandando sobre ella, como antes.
- Páginas de 2 MB de OPcache: cada bloque se pide una sola vez en todo el servidor (el avance va en la memoria compartida); antes cada trabajador volvía a pedir los mismos bloques desde el principio (en el taller, 69 llamadas a `madvise` para unos 17 bloques; ahora 41 para 30 bloques). `opmelt_info()` informa, para todo el servidor, `colapsos_hechos`, `colapsos_fallidos`, `colapso_us_total`, `colapso_us_max` (lo que tardó la llamada más lenta, con el bloqueo de OPcache tomado) y `colapso_ultimo_errno`. Una llamada desde memoria que no es la compartida de OPcache ya no apaga los colapsos de ese trabajador. Un bloque que falla por falta de memoria pasajera se reintenta; tras 32 fallos de esos en un proceso, se queda en páginas de 4 KB.
- Medición: `pruebas/compara.py` no sigue las redirecciones (compara código, destino y cuerpo), cuenta como distinta una ruta con 5xx o sin respuesta aunque las dos coincidan, comprueba el código esperado de cada ruta (`pruebas/rutas-codigos.txt`), solo normaliza el puerto de cada servidor (y en WordPress el de instalación, solo en los `guid`) y sale con 1 si algo difiere; `COMPARA_DESPLAZA` y `COMPARA_GUARDADO` comparan con otro servidor o con respuestas guardadas. `pruebas/pasada.py` hace una pasada en frío con varias peticiones a la vez y guarda las respuestas. Variantes `Et` y `Eo` (solo el código o solo OPcache en páginas de 2 MB) y en `rota.py` la parte del ahorro de `Eg` que conserva cada una, con su intervalo. `vps/paginas-partes.sh` y `vps/poca-memoria.sh`: partes, PSS, arranque, varios pools, varios maestros y poca memoria en el VPS.
- `docker/motor.sh` exige ahora un perfil de entrenamiento completo (un `.gcda` por cada objeto con contadores, `gdb` sin errores) y con actividad, guarda el registro de `gdb` y apunta el destino de cada redirección del entrenamiento. Se para si `curl` falla, si hay un 5xx o si una ruta cambia de código entre vueltas.
- Medición: `pruebas/memoria-paginas.py` da el pico de PHP por petición, la memoria residente de cada trabajador y el PSS del servidor entero.
- Probado y no incluido: dos funciones de WordPress reescritas a mano en Rust (un 5,1 % menos de CPU en WordPress, nada en Drupal) y otros tres intentos sin ganancia. Opmelt es para cualquier aplicación PHP y no lleva código hecho para una sola; `FINDINGS.md` cuenta lo aprendido.
- Lo medido en el VPS llevaba dentro ese experimento, apagado. La extensión publicada se recompiló sin él y se comprobó otra vez en el contenedor del portátil (25 rutas iguales y el mismo pico de memoria por página, con 0,2 KB de margen); sus tiempos no se han vuelto a medir en el VPS.
- README: línea de tiempo del proyecto (`imagenes/timeline.svg`).

## 0.2.6 — 22-12-2026
- `instala/ubuntu.sh`: instala la extensión en el PHP-FPM de los paquetes de Ubuntu y Debian, como cualquier extensión (`phpize`, `mods-available/opmelt.ini`, `phpenmod -s fpm`).
  - Antes de tocar nada elige el pool en la configuración efectiva de FPM (`php-fpm -tt`; el primero o `--pool`), comprueba que el servicio arranca con esa configuración y apunta lo que responde el pool por FastCGI (`instala/fcgi.php`): versión de PHP, su php.ini y la construcción de Opmelt. Se para sin cambios con FPM parado, con `chroot`, con `open_basedir`, sin `.php` en `security.limit_extensions`, si hay un `opmelt.so`, un `opmelt.ini` o una entrada en `conf.d` sin registro de que los instaló él, y si el `opmelt.so` que instaló cambió después. Un `opmelt.ini` editado a mano es lo normal (ahí va `opmelt.lib`): al instalar de nuevo se respeta.
  - Es una transacción: un fallo o una interrupción (INT, TERM, HUP) antes de confirmar deshace todo, vuelve a arrancar FPM si se cayó y exige ver otra vez la respuesta de antes. Si no lo consigue, lo dice y deja el respaldo en `/var/lib/opmelt/respaldo`.
  - Sustituye el `.so` por renombrado, tiene cerrojo contra dos instaladores a la vez y `--quita` espera a que el pool responda sin Opmelt y borra solo lo suyo que siga igual.
  - `instala/fcgi.php` lee el protocolo con un plazo total, comprueba versión, identificador y fin de petición, y exige cabeceras y estado 200.
  - Probado con `instala/prueba.sh` (negativas, fallos reales después del respaldo, SIGTERM a mitad, varios pools en un archivo; cada vez se compara `/etc/php`, el directorio de extensiones y `/var/lib/opmelt` con lo de antes): Ubuntu 24.04 (PHP 8.5.13, PPA de Ondřej Surý) con y sin systemd, y Debian 12 (8.5.14, packages.sury.org) sin systemd. Las 32 comprobaciones, bien en los tres.
  - Corregido al probarlo: al deshacer, `cp -a respaldo/confd/. conf.d/` dejaba `conf.d` con los permisos del respaldo (700).
- La extensión se llama ahora `opmelt` (`opmelt.so`, `opmelt_info()`; `nativo_info()` sigue como alias) y anuncia su versión y su construcción en `opmelt_info()` y `phpinfo()`. Solo compila con PHP sin hilos, x86-64 y la máquina virtual híbrida.
- Ajustes en php.ini: `opmelt.lib`, `opmelt.paginas`, `opmelt.graba`, `opmelt.falta` y `opmelt.enlaza`. Un ajuste en php.ini, aunque esté vacío, manda sobre su variable `NATIVO_*`.
- La biblioteca solo se carga si es de confianza: ruta absoluta sin enlaces simbólicos, de root y sin escritura para grupo ni otros (también cada carpeta), ELF x86-64 sin RPATH ni RUNPATH. Se carga el mismo archivo que se comprobó y su sha256 queda en `opmelt_info()`. Tienen que coincidir la versión del PHP en marcha, la de la extensión y la de la biblioteca. También se rechaza si declara dependencias (`DT_NEEDED`), con el JIT de OPcache, con `opcache.file_cache` y con un observador de Zend (Xdebug). Con OPcache apagado se carga pero no se enlaza nada. Cada rechazo deja su motivo en `opmelt_info()` y un aviso en el registro de FPM, o en el diario de systemd si FPM corre bajo systemd (comprobado con la configuración de errores de las distribuciones, `display_startup_errors` apagado), y la página sale igual. Probado con `pruebas/carga-segura.sh` (29 casos).
- Los archivos de diagnóstico (`graba`, `falta`, `muestrea`) se abren sin seguir un enlace en el último tramo de la ruta (las carpetas no se comprueban) y sin esperar (una FIFO sin lector no bloquea el arranque); uno que ya exista solo se usa si es un archivo normal del mismo usuario sin permisos para grupo ni otros; uno nuevo se crea con 600 (si no, aviso y no se escribe).
- Las tablas de la biblioteca se comprueban antes de usarlas, empezando por la propia `nativo_biblioteca` antes de leer su versión: que estén dentro de la biblioteca con los permisos debidos (lo que Opmelt escribe, fuera de las páginas RELRO, que el cargador deja de solo lectura; con el mismo redondeo a página que glibc), las funciones ordenadas con su identificador dentro de la tabla, sus tamaños acotados y cada puerta dentro de su sección.
- Índices de manejadores de Zend: PHP no publica cuántos tiene. Al cargar una biblioteca se recorren las combinaciones que mira PHP para elegir manejador (`zend_vm_set_opcode_handler` y su variante con tipos) y se rechaza cualquier índice por encima del más alto encontrado. En PHP 8.5.13 da 3492, el mismo que el código fuente (la entrada 3493 es el manejador nulo). Añade entre 0,05 y 0,12 s al arrancar FPM (medido en el CLI del taller), solo con biblioteca.
- `pruebas/distro-nativa.sh`: funciones nativas con el PHP de cada distribución (recompilador en el taller, gcc con las cabeceras de la distribución), comparadas con ese PHP sin Opmelt en el CLI y en FPM. Bien en los tres (Ubuntu 8.5.13 con y sin systemd, Debian 8.5.14): 101 funciones en la biblioteca; en el CLI 33, 6 y 67 enlazadas con la misma salida; en FPM 106 enlazadas y las tres páginas iguales.
- Las 25 rutas de prueba, iguales que con PHP con la biblioteca de 68 funciones (89 enlazadas).
- Perfilador de bucles para diagnóstico: `opmelt.muestrea=<archivo>` (`ext/muestra.c`).
  - Cada periodo de CPU del proceso guarda la instrucción PHP en curso, la pila PHP y el punto del motor. En este núcleo el periodo es el tick, unos 4 ms.
  - Lo analiza `pruebas/bucles.py`: tiempo dentro de cada bucle PHP por ruta, con intervalo por remuestreo de peticiones. Necesita un PHP con símbolos (`docker/motor-simbolos.sh`, mismas opciones que la imagen oficial).
  - Validado con `pruebas/muestra-valida.php`. Las 25 rutas salen iguales con él encendido, y en CLI no tiene un coste medible.
  - Primer resultado (200 rondas más una confirmación independiente) en el contenedor de medición:
    - el único bucle que pasa el criterio fijado antes es el reparto de hooks de WordPress (`WP_Hook::apply_filters`, 4-7 % de la CPU de cada página);
    - en Drupal no hay ningún bucle confirmado.
- Experimento: caché de llamadas por nombre, `opmelt.llamadas=1` (`ext/llamadas.c`). **Apagada por defecto y sin efecto medible.**
  - Recuerda, dentro de cada petición, qué función corresponde al nombre de `call_user_func(_array)`. Solo con funciones globales ordinarias; todo lo demás lo resuelve PHP como siempre. Si otra extensión ya usa ese punto, no se enciende.
  - Salida igual que PHP en `pruebas/llamadas-nombre.php` (avisos, excepciones, referencias, closures, métodos, funciones definidas después) y en las 25 rutas. En FPM, 87 % de aciertos.
  - Medida en WordPress (`rota.py 18 8 VARIANTES="P E K"`, 4 páginas, muestreador apagado). Criterio fijado antes: extremo superior de K/P < 0,99.
    - En el portátil: K/P 0,997 [0,989-1,006] y K/E 1,001 [0,990-1,012].
    - En el VPS (`vps/autoload-llamadas.sh`): K/E 0,996 [0,993-0,999] y K/P 0,996 [0,994-0,999]. Ahorra un 0,4 % de verdad, pero no llega al criterio: se queda apagada.
    - El perfilador atribuía un 2 % a resolver esos nombres; quitar esa búsqueda no lo recupera.
- Medido: el autoloader de Composer optimizado en Drupal (`composer dump-autoload --optimize`; solo configuración, sin Opmelt) **ahorra un 6 % de CPU con PHP oficial**.
  - El mapa de clases pasa de 99 a 6569 clases. Las 25 rutas salen iguales.
  - Resultado en 4 páginas de Drupal sin caché (18 reinicios); el criterio fijado antes era un extremo superior < 0,99:
    - en el portátil: 0,948 [0,935-0,960];
    - en el VPS: 0,942 [0,939-0,945] (login 0,902), con control de igual a igual de 1,000 [0,996-1,003].
  - Desde la 0.2.6 el sitio de prueba usa el autoloader optimizado (`docker/instala.sh`; `AUTOLOAD=sin` deja el de siempre). Las cifras de Drupal anteriores no se comparan directamente con las nuevas.
  - `pruebas/autoload-variantes.sh pon|quita` deja los dos autoloaders para compararlos (variantes `Po` y `Ps`).

## 0.2.5 — 21-12-2026
- Medido en un VPS Linux (KVM, 12 vCPU Haswell, sin contadores de hardware; aislado y borrado al acabar), con mucha más precisión que el portátil (intervalos de unos ±0,3 % en la campaña principal). La extensión sola no mostró sobrecoste en este VPS: 0,99739 [0,99482-0,99988] frente a PHP oficial (veredicto previo «sin resolver»: el intervalo queda justo por debajo de 1, sin confirmación independiente), y bajo carga con 1, 2 y 4 trabajadores, sin efecto detectable. Las 68 funciones nativas cuestan entre un 2 y un 3 % más de procesador que la extensión sola (WordPress, un 3,5-4,4 %), también bajo carga: no se recomienda cargar esa biblioteca. La biblioteca con un 41 % menos de código, sin cambio de procesador detectable (M/L 1,00008 [0,99621-1,00416]; cumple el margen fijado), ni separación en memoria y arranque. Cargarla sin enlazar cuesta un 0,3 %; enlazar y ejecutar el código nativo, un 2,3 %. Ninguna función cumple los umbrales de selección por beneficio fijados antes de mirar las cifras. Memoria y arranque, valores similares en estas mediciones. Detalles en `FINDINGS.md`; datos guardados fuera del repositorio; `vps/mide.sh` los reproduce.
- `NATIVO_ENLAZA=no` (solo diagnóstico): carga la biblioteca y busca cada función, pero no enlaza ninguna; `nativo_info()` da `encontradas_sin_enlazar`. Variante `C` en `pruebas/variantes.py`.
- `vps/mide.sh`: modos `c` (E, C y L), `m <carpeta>` (M frente a L en procesador, memoria y arranque, con L comprobada contra la pasada completa y parejas alternadas; resumen en `vps/compara-m.py`) y `carga` (`pruebas/carga-variantes.py`: P, E, L y M con 1, 2 y 4 trabajadores y h y 2h clientes; procesador por petición, peticiones por segundo, p50/p95/p99, errores, PSS, robo y presión de CPU).
- `pruebas/arranque.py` acepta `BIB=` (arranque en frío con biblioteca); `memoria.py` y `arranque.py` comprueban después de medir qué biblioteca había cargada de verdad. `pruebas/rota.py` da el veredicto de los tres pares con los extremos sin redondear (y si M/L cumple el margen de 1,01). `pruebas/recalcula.py` los recalcula desde los crudos. La comprobación de variantes acepta OPcache caído por azar en una dirección múltiplo de 2 MB (sin páginas de 2 MB).
- Páginas de 2 MB apagadas por defecto. Separadas en dos interruptores y medidas por separado: no dan un ahorro de procesador estable (un contraste de cinco, 0,956; los demás, sin efecto detectable) y suben unos 8-9 MB de memoria PSS con cuatro trabajadores. Se encienden con `NATIVO_PAGINAS=2m`, o por partes con `NATIVO_TEXTO=2m` (código de PHP y de la biblioteca) y `NATIVO_OPCACHE=2m|alineada`. `NATIVO_PAGINAS=4k` las apaga y manda sobre todo.
- `nativo_info()` dice lo pedido (`paginas_pedidas`, las variables tal cual) y lo que `/proc/self/smaps` muestra en el proceso (`paginas`, «desconocido» si no se puede leer o no se reconoce la memoria de OPcache; bytes en 2 MB del código de PHP, de la biblioteca y de OPcache), los fallos al remapear el código (`texto_fallo`) y al pasar OPcache a 2 MB (`fallos_colapso`). Con THP en «never» solo se deja de remapear el código; OPcache puede pasar igual a 2 MB.
- Medida la extensión con los valores por defecto sobre PHP-FPM oficial, rotando las variantes entre los tres servidores (`pruebas/rota.py`, con el criterio fijado antes de medir): sola, 1,019 [1,006-1,032], un sobrecoste de procesador por petición cercano al 2 %; con 68 funciones, 0,996 [0,980-1,011], sin mejora neta frente a PHP. En el simulador no aparece un aumento reproducible de instrucciones; la colocación en memoria es una hipótesis por comprobar con contadores de hardware. Memoria: igual que PHP (97,4 frente a 97,5 MB).
- Probado: `NATIVO_MARCADOR=si_hace_falta` (el marcador de grabación en la memoria del propio proceso cuando no hay biblioteca) y `NATIVO_ACTIVA=si_hace_falta` (sin aviso en cada petición si nada lo necesita). Apagados por defecto; no se detectó efecto de ninguno (1,007 [0,987-1,026] y 1,012 [0,998-1,026]). `nativo_info()` dice `marcador` y `aviso_por_peticion`. Cerrada aquí la búsqueda de la causa: sin contadores de hardware no se puede seguir en este portátil.
- Probado: menos incrustado en el código generado. Con los límites normales de gcc para `-O3`, el código de las 68 funciones ocupa un 41 % menos (bajar `inline-unit-growth` o `large-function-growth` no cambia nada), pero no se detectó cambio de procesador (1,003 [0,979-1,024] frente a la biblioteca de ahora). Sigue como está. `pruebas/por-funcion.py`: instrucciones y fallos de caché de código por función y por grupo (código generado, `execute_ex`, manejadores de Zend, resto) en dos perfiles del simulador.
- `pruebas/compara.py`: también limpia el `form-…` al azar de Drupal cuando va dentro de JSON escapado (`\u0022form-…\u0022`); antes podía dar una diferencia falsa en `/node/1` con sesión de administrador.
- `vps/`: lleva el proyecto a un Linux x86-64 con Docker y repite allí las mediciones en orden (`empaqueta.sh`, `prepara.sh`, `mide.sh`; ver `vps/LEEME.md`). `docker/instala.sh` acepta `DRUPAL_V` y `WP_V` para instalar las versiones medidas.
- `pruebas/contadores.py`: instrucciones, ciclos, cachés, TLB y saltos por petición de cada variante con `perf stat`, en cuadrado latino, cada grupo de eventos en su tanda. `pruebas/variantes.py`: lo común a `rota.py` y `contadores.py`.
- `pruebas/rota.py` acepta otras variantes (`VARIANTES="E Em Ea"`) y guarda el entorno de cada servidor, lo que respondió `nativo_info()`, PID y momento de arranque de cada trabajador, y la identidad de la extensión y la biblioteca. `repite.py` reparte los procesadores según la máquina (con 12 o más, como hasta ahora).
- `pruebas/rota.py`: calibra los tres servidores con PHP oficial (`CALIBRA=1`) y rota las variantes entre ellos en cuadrado latino. `pruebas/por-objeto.py`: instrucciones por objeto (php-fpm, cada biblioteca) en dos perfiles del simulador.
- `docker/sirve.sh` termina con error si algún servidor no arranca.
- `NATIVO_CUENTA_INTERNADO=1` (solo para medir): cuenta las búsquedas de claves internadas de `unserialize()` (llamadas, bytes, largos, encontradas y ciclos) y simula cachés pequeñas. `pruebas/cuenta-internado.py` da el resumen por página.
- Probado y descartado: una caché de 1.024 claves internadas para `unserialize()`. Acertaba el 84 % en Drupal y daba la misma salida, pero mirarla cuesta casi lo mismo que la búsqueda de OPcache: una estimación exploratoria da un ahorro del 0,1-0,2 %, que no queda demostrado; en las páginas, sin mejora detectable en dos campañas con los papeles cambiados (1,008 [0,993-1,025] combinadas). Detalles en `FINDINGS.md`.
- `pruebas/verifica-paginas.py`: qué muestra `smaps` en páginas de 2 MB en un proceso (código, por el dispositivo e inodo del ejecutable; OPcache, el único mapeo compartido de su tamaño exacto, o se para).
- `pruebas/arranque.py`: procesador del arranque en frío hasta servir las cuatro páginas, contando también el proceso que inicia los módulos y se va al pasar a segundo plano (`MIDE_ARRANQUE=1` en `sirve.sh`, con `pruebas/cpu-proceso.py`), y esperando a que todos los procesos queden parados.
- `pruebas/repite.py` guarda cada medida (procesador de cada petición, por reinicio, página y servidor, con el orden de cada vuelta, los PID y el entorno) en `/obra/datos` o en `GUARDA=`, y se para si cambia un trabajador. `pruebas/memoria.py` lee cada proceso una vez, se para si cambian los procesos mientras lee y da el PSS mínimo y máximo por trabajador.
- `pruebas/perfil-cpu.py`, `perfil-cpu-informe.py` y `perfil-pilas.py`: perfil de procesador por grupos (intérprete, tablas, asignador, código nativo) y pilas de las funciones más caras, con sus comprobaciones.
- ASLR: la memoria de OPcache ya no cae siempre en la misma dirección; el hueco de 2 MB se elige al azar en cada arranque. El motor ajustado se recomienda con `PIE=1`: misma velocidad (1,007) y código en dirección al azar.
- `pruebas/carga.py`: varios usuarios a la vez, con peticiones por segundo, mediana, p95 y procesador por petición. Con 8 usuarios, entre un 13 y un 17 % menos procesador por petición que PHP.
- `ASSIGN_DIM` en C (`$a[clave] = valor` sobre un array propio cuando la clave ya existe y soltar el valor viejo no puede ejecutar PHP); lo demás sigue en Zend. En pruebas sueltas, unos 2,8 ns menos por asignación; en la portada de WordPress entra el 36 % de esas asignaciones, demasiado poco para verse en las páginas. Prueba de casos delicados en `pruebas/adim.php` (salida, memoria y valgrind iguales).
- Medido sobre PHP-FPM oficial, sin recompilar PHP: la extensión sola con páginas de 2 MB dio 0,961 y 0,967 en dos tandas; las 68 funciones nativas encima no mejoran (1,002 y 1,003). Al separar después las dos partes de las páginas, ese ahorro no se pudo confirmar de forma estable (ver arriba).
- Medida la frontera de llamada entre código nativo e interpretado: con la compilación de las páginas cuesta lo mismo que una llamada nativa directa y algo menos que el intérprete. Descartado ejecutar las funciones interpretadas sin salir del código nativo.
- Contadores fieles (`--cuenta`, ABI 5): 8 por función (llamadas reales, reentradas, instrucciones, delegadas a Zend, fines y salidas), más las delegaciones de las rutinas de apoyo. `perfila.py` exige un solo proceso; `cuenta-informe.py` hace el resumen.
- `repite.py` comprueba en cada reinicio que el servidor arrancó y que la biblioteca cargada es la pedida (ruta, fecha y tamaño, que ahora da `nativo_info()`) y está enlazada, o que no hay ninguna. `cuenta-informe.py` se detiene si las entradas de alguna función no cuadran con sus salidas.
- Probado y descartado: elegir las funciones por el trabajo que hacen en C (1,001 frente al motor; el criterio de siempre, 0,997).
- `FINDINGS.md` matizado tras una revisión externa: lo de la memoria es una hipótesis, «2 de 1.566» no es un techo general, y los intervalos dicen «no se detectó mejora», no «cero».
- `ROADMAP.md`: hoja de ruta de lo que aún se puede mejorar, con el techo y lo probable de cada punto, y lo que no se hará.
- Probado y descartado: rehacer los resultados de `unserialize()` desde plantillas. En Drupal es el 28,5 % de las instrucciones del login; la prueba ahorró un 6 % de instrucciones, pero el tiempo no cambió (0,994 en dos mediciones). Detalles en `FINDINGS.md`.
- Medido el JIT de PHP frente a Opmelt: en estas páginas el JIT gasta más procesador que PHP normal (1,024 a 1,065); el motor ajustado sin JIT sigue siendo lo mejor. Detalles en `FINDINGS.md`.
- Probado y descartado: deducir los tipos con el analizador de PHP y quitar comprobaciones. Igual que PHP en todas las pruebas, pero sin ganancia en las páginas (1,012).
- Probado y descartado: BOLT sobre el motor (1,014; solo funciona en su modo más débil) y el código nativo compilado pequeño (1,033).
- `pruebas/tipos.php`: prueba de casos delicados (desbordamientos, referencias, globales, tipos mezclados).
- `pruebas/repite.py`: `CALIENTA=n` peticiones de calentamiento (con JIT hacen falta unas 5 por página).
- `pruebas/simula-varios.py`: `motor,-` simula con la extensión y sin biblioteca nativa.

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
