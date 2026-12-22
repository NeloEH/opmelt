#!/bin/bash
# carga-segura.sh [opmelt.so] [biblioteca]: comprueba en el CLI los ajustes de php.ini y los rechazos al cargar la biblioteca (ruta, permisos, enlaces, ELF, version).
# Cada caso dice lo esperado y lo obtenido; termina con error si alguno no coincide. No toca los servidores.
SO=${1:-/obra/ext/modules/opmelt.so}; LIB=${2:-/obra/sel68g.so}
T=$(mktemp -d /tmp/carga-segura.XXXX); trap 'rm -rf "$T"' EXIT
P="php -n -d zend_extension=$SO -d opcache.enable_cli=1 -d opcache.jit=disable"
I='$i = opmelt_info(); echo json_encode(["activo" => $i["activo"], "motivo" => $i["apagado_por"] ?? "", "sha" => $i["biblioteca_sha256"] ?? ""]);'
mal=0
caso() { # caso <nombre> <texto esperado en la salida> <entorno> <opciones>
	local r; r=$(env $3 $P $4 -r "$I" 2>/dev/null)
	if [[ "$r" == *"$2"* ]]; then echo "bien  $1: $r"; else echo "MAL   $1: espera «$2», da $r"; mal=1; fi
}
caso "sin biblioteca" '"activo":false,"motivo":""' "" ""
caso "biblioteca por php.ini" '"activo":true' "" "-d opmelt.lib=$LIB"
caso "biblioteca por variable" '"activo":true' "NATIVO_LIB=$LIB" ""
caso "php.ini vacio manda sobre la variable" '"activo":false,"motivo":""' "NATIVO_LIB=$LIB" "-d opmelt.lib="
caso "ruta relativa" 'ruta absoluta' "" "-d opmelt.lib=sel68g.so"
caso "no existe" 'no existe' "" "-d opmelt.lib=/obra/no-existe.so"
cp "$LIB" "$T/lib.so"; chmod 755 "$T"
caso "carpeta escribible por otros (/tmp)" '/tmp debe ser de root' "" "-d opmelt.lib=$T/lib.so"
mkdir -p /opt/opmelt-prueba; chmod 755 /opt/opmelt-prueba; cp "$LIB" /opt/opmelt-prueba/lib.so; chmod 644 /opt/opmelt-prueba/lib.so
caso "carpeta segura" '"activo":true' "" "-d opmelt.lib=/opt/opmelt-prueba/lib.so"
chmod 666 /opt/opmelt-prueba/lib.so
caso "archivo escribible por otros" 'lib.so debe ser de root' "" "-d opmelt.lib=/opt/opmelt-prueba/lib.so"
chmod 644 /opt/opmelt-prueba/lib.so; chown 33 /opt/opmelt-prueba/lib.so
caso "archivo de otro usuario" 'lib.so debe ser de root' "" "-d opmelt.lib=/opt/opmelt-prueba/lib.so"
chown 0 /opt/opmelt-prueba/lib.so; ln -sf /opt/opmelt-prueba/lib.so /opt/opmelt-prueba/enlace.so
caso "enlace simbolico" 'enlace simbolico' "" "-d opmelt.lib=/opt/opmelt-prueba/enlace.so"
cp /etc/hostname /opt/opmelt-prueba/texto.so; chmod 644 /opt/opmelt-prueba/texto.so
caso "no es ELF" 'no es un ELF' "" "-d opmelt.lib=/opt/opmelt-prueba/texto.so"
# bibliotecas pequenas hechas aqui: sin dependencias salvo la primera; las tablas, como las de recomp, pero con un defecto cada una
X="$(php-config --includes) -I$(dirname "$SO")/.. -I/trabajo/ext"; Q=/opt/opmelt-prueba
hace() { echo "$2" > "$T/$1.c"; gcc -shared -fPIC -O1 $X -o "$Q/$1.so" "$T/$1.c" $3 && chmod 644 "$Q/$1.so"; }
hace con-dependencia '#include <math.h>
double f(double x) { return cos(x); }' "-lm"
caso "declara dependencias" 'declara dependencias' "" "-d opmelt.lib=$Q/con-dependencia.so"
hace sin-tablas 'int x;' "-nostdlib"
caso "ELF sin las tablas" 'le falta nativo_biblioteca' "" "-d opmelt.lib=$Q/sin-tablas.so"
T0='#include "nativo.h"
#include "php_version.h"
__attribute__((section("puertas"))) void p(void) {}
extern char __start_puertas[], __stop_puertas[]; void *nativo_limites[2] = { __start_puertas, __stop_puertas };
static const uint32_t e[1] = { 0 }; static void *const d[1] = { (void *) p }; static void *const fuera[1] = { (void *) 1 };'
hace muchas "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 0 }}; nativo_lib nativo_biblioteca = { NATIVO_ABI, 1u << 21, 0, fns, 0, 0, 0, PHP_VERSION };" "-nostdlib"
caso "tabla de funciones mas larga que la biblioteca" 'tablas de la biblioteca no validas: tabla de funciones' "" "-d opmelt.lib=$Q/muchas.so"
hace puerta "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, fuera, 1, 0 }}; nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 0, fns, 0, 0, 0, PHP_VERSION };" "-nostdlib"
caso "puerta fuera de su seccion" 'puerta fuera de su seccion' "" "-d opmelt.lib=$Q/puerta.so"
hace orden "$T0
static const nativo_fn fns[2] = {{ 2, 1, e, d, 1, 0 }, { 1, 1, e, d, 1, 1 }}; nativo_lib nativo_biblioteca = { NATIVO_ABI, 2, 0, fns, 0, 0, 0, PHP_VERSION };" "-nostdlib"
caso "funciones sin ordenar" 'sin ordenar' "" "-d opmelt.lib=$Q/orden.so"
hace buena "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 0 }}; nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 0, fns, 0, 0, 0, PHP_VERSION };" "-nostdlib"
caso "tablas correctas (biblioteca minima)" '"activo":true' "" "-d opmelt.lib=$Q/buena.so"
hace ident "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 1 }}; nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 0, fns, 0, 0, 0, PHP_VERSION };" "-nostdlib"
caso "identificador de funcion fuera de la tabla" 'identificador de una funcion' "" "-d opmelt.lib=$Q/ident.so"
hace manejador "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 0 }}; static const uint32_t mi[1] = { 1u << 24 }; static void *mm[1];
nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 1, fns, mi, mm, 0, PHP_VERSION };" "-nostdlib"
caso "indice de manejador fuera de la tabla de PHP" 'indice de manejador fuera' "" "-d opmelt.lib=$Q/manejador.so"
hace relro "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 0 }}; static const uint32_t mi[1] = { 1 }; static void *const mm[1] = { (void *) p };
nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 1, fns, mi, (void **) mm, 0, PHP_VERSION };" "-nostdlib -Wl,-z,relro,-z,now"
readelf -lW "$Q/relro.so" | grep -q GNU_RELRO && caso "tabla de manejadores en la zona RELRO (solo lectura tras cargar)" 'tabla de manejadores' "" "-d opmelt.lib=$Q/relro.so" || { echo "MAL   la biblioteca de prueba no tiene RELRO"; mal=1; }
hace manejador-bueno "$T0
static const nativo_fn fns[1] = {{ 1, 1, e, d, 1, 0 }}; static const uint32_t mi[1] = { 1 }; static void *mm[1];
nativo_lib nativo_biblioteca = { NATIVO_ABI, 1, 1, fns, mi, mm, 0, PHP_VERSION };" "-nostdlib"
caso "indice de manejador valido" '"activo":true' "" "-d opmelt.lib=$Q/manejador-bueno.so"
caso "JIT encendido" '"motivo":"no se usa con opcache.jit"' "" "-d opmelt.lib=$LIB -d opcache.jit=tracing -d opcache.jit_buffer_size=16M"
caso "cache en disco" '"motivo":"no se usa con opcache.file_cache"' "" "-d opmelt.lib=$LIB -d opcache.file_cache=$T"
# registros (opmelt.graba): solo para su dueno; uno que ya existe con permisos de mas, o un enlace, se rechaza con aviso
aviso() { local r; r=$(env $P -d opmelt.graba="$2" -r 'echo "ok";' 2>&1); if [[ "$r" == *"$3"* ]]; then echo "bien  $1"; else echo "MAL   $1: espera «$3», da $r"; mal=1; fi; }
aviso "registro nuevo" "$T/nuevo.vol" "ok"; [ "$(stat -c %a "$T/nuevo.vol")" = 600 ] && echo "bien  registro nuevo con permisos 600" || { echo "MAL   registro nuevo: $(stat -c %a "$T/nuevo.vol")"; mal=1; }
touch "$T/abierto.vol"; chmod 644 "$T/abierto.vol"; aviso "registro con permisos 644" "$T/abierto.vol" "sin permisos para grupo ni otros"
ln -sf "$T/nuevo.vol" "$T/enlace.vol"; aviso "registro que es un enlace" "$T/enlace.vol" "no se pudo abrir"
mkfifo -m 600 "$T/fifo.vol"; aviso "registro que es una FIFO sin lector (no se queda esperando)" "$T/fifo.vol" "no se pudo abrir"
rm -rf /opt/opmelt-prueba
[ $mal = 0 ] && echo "carga-segura: todo bien" || { echo "carga-segura: hay fallos"; exit 1; }
