# Cambios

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
