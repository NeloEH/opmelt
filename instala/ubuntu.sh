#!/bin/bash
# instala/ubuntu.sh [--quita] [--php 8.5] [--pool www]: instala Opmelt (opmelt.so) en el PHP-FPM de los paquetes de Ubuntu y Debian, como cualquier extension.
#   Antes de tocar nada: elige el pool en la configuracion efectiva de FPM (php-fpm -tt), comprueba que el servicio arranca con esa configuracion y le
#   pide por FastCGI una pagina de prueba. Lo que responde (version de PHP, su php.ini y la construccion de Opmelt, o ninguna) es la identidad de antes.
#   Compila con phpize, copia opmelt.so al directorio de extensiones, escribe /etc/php/<v>/mods-available/opmelt.ini, la activa solo en FPM (no en el
#   CLI), recarga y espera la construccion nueva.
#   Es una transaccion: un fallo o una interrupcion antes de confirmar deshace todo, vuelve a arrancar FPM si hace falta y exige ver otra vez la
#   identidad de antes. Si no se consigue, conserva el respaldo en /var/lib/opmelt/respaldo y lo dice.
#   Solo toca lo suyo: si hay un opmelt.so, un opmelt.ini o un enlace en conf.d que no instalo este script, o un opmelt.so que cambio despues, no sigue.
#   --quita: la desactiva, recarga, comprueba que el pool responde sin Opmelt y borra los archivos que instalo y siguen iguales; un opmelt.ini cambiado
#   a mano se guarda en /var/lib/opmelt.
# Pools no admitidos (se para sin tocar nada): con chroot, con open_basedir o sin .php en security.limit_extensions; y un FPM parado.
# Sin biblioteca nativa: solo la extension. Para una biblioteca, opmelt.lib en opmelt.ini (ruta absoluta, de root y sin escritura para otros).
set -euo pipefail
V=8.5; MODO=instala; POOL=
while [ $# -gt 0 ]; do case "$1" in
	--quita) MODO=quita ;; --php) V=$2; shift ;; --pool) POOL=$2; shift ;;
	*) echo "uso: $0 [--quita] [--php 8.5] [--pool www]" >&2; exit 2 ;; esac; shift; done
AQUI=$(cd "$(dirname "$0")" && pwd); EXT=$AQUI/../ext
FPM=php-fpm$V; CLI=php$V; SERVICIO=php$V-fpm; ETC=/etc/php/$V; INI=$ETC/mods-available/opmelt.ini; CONF=$ETC/fpm/php-fpm.conf; CONFD=$ETC/fpm/conf.d
PHPINI=$ETC/fpm/php.ini; REG=/var/lib/opmelt; ANOTA=$REG/instalado; RESP=$REG/respaldo; CERROJO=/run/lock/opmelt-instala.lock
muere() { echo "ubuntu.sh: $*" >&2; exit 1; }
dice() { echo "== $*"; }

[ "$(id -u)" = 0 ] || muere "hay que ejecutarlo como root (sudo)"
[ "$(uname -m)" = x86_64 ] || muere "Opmelt solo funciona en x86-64"
command -v $FPM > /dev/null || muere "no esta $FPM (paquete php$V-fpm)"
command -v $CLI > /dev/null || muere "no esta $CLI (paquete php$V-cli)"
command -v phpenmod > /dev/null || muere "falta phpenmod (paquete php-common)"
# el cerrojo es un archivo fijo, fuera de lo que se instala o se quita: nunca se borra. Lo que se arranque desde aqui (FPM) no lo hereda: 9>&-
mkdir -p /run/lock; exec 9>> $CERROJO; chmod 600 $CERROJO; flock -n 9 || muere "ya hay otro ubuntu.sh en marcha"
EXTDIR=$($CLI -r 'echo ini_get("extension_dir");'); [ -d "$EXTDIR" ] || muere "no encuentro el directorio de extensiones"
SO=$EXTDIR/opmelt.so
[ -d $REG ] || { mkdir -p $REG; chmod 700 $REG; }
[ -e $RESP ] && muere "hay un respaldo de una vez que no se pudo deshacer ($RESP): revisalo y borralo antes de seguir"

# --- la transaccion: ESTADO=cambiando desde que hay respaldo hasta confirmar ---
ESTADO=inicio; PRUEBA=; T=; MOVIDO=; ID0=
limpia_reg() { [ -d $REG ] && [ -z "$(ls -A $REG)" ] && rmdir $REG; true; }
quita_prueba() { [ -n "$PRUEBA" ] && rm -rf "$PRUEBA"; PRUEBA=; }
final() {
	local rc=$1; set +e; trap - EXIT INT TERM HUP
	if [ "$ESTADO" = cambiando ]; then
		echo "ubuntu.sh: deshago los cambios" >&2
		if restaura && recupera; then rm -rf $RESP; echo "ubuntu.sh: vuelve a estar lo de antes (comprobado: el pool responde $ID0)" >&2
		else echo "ubuntu.sh: OJO: no se pudo volver del todo a lo de antes. El respaldo queda en $RESP; antes el pool respondia $ID0. Revisa $SERVICIO" >&2; fi
		[ "$rc" = 0 ] && rc=1
	fi
	rm -rf "$ANOTA.nuevo"; quita_prueba; [ -n "$T" ] && rm -rf "$T"; limpia_reg; exit "$rc"
}
trap 'final $?' EXIT; trap 'exit 130' INT; trap 'exit 143' TERM; trap 'exit 129' HUP

# --- el pool, de la configuracion efectiva, y el servicio que la usa ---
CFG=$($FPM -tt --fpm-config $CONF 2>&1) || muere "$FPM -tt falla: la configuracion de FPM no es valida"
CFG=$(sed -nE 's/^\[[^]]*\] NOTICE: //p' <<< "$CFG" | sed -E 's/^\t//')
pools() { sed -nE 's/^\[([^]]+)\]$/\1/p' <<< "$CFG" | grep -vx global; }
campo() { awk -v p="[$1]" -v k="$2" '/^\[/ { en = ($0 == p); next } en { i = index($0, " = "); if (i && substr($0, 1, i - 1) == k) { print substr($0, i + 3); exit } }' <<< "$CFG"; }
NOM=${POOL:-$(pools | head -1)}
[ -n "$NOM" ] && pools | grep -qxF "$NOM" || muere "no existe el pool ${POOL:-(ninguno)} en la configuracion de $FPM ($(pools | tr '\n' ' '))"
SOCK=$(campo "$NOM" listen); [[ "$SOCK" =~ ^[0-9]+$ ]] && SOCK=127.0.0.1:$SOCK
[ -n "$SOCK" ] && [ "$SOCK" != undefined ] || muere "el pool $NOM no tiene listen"
case "$(campo "$NOM" chroot)" in ""|undefined) ;; *) muere "el pool $NOM usa chroot: no esta admitido (no se ha tocado nada)" ;; esac
awk -v p="[$NOM]" '/^\[/ { en = ($0 == p); next } en && /^php_(admin_)?value\[open_basedir\] = /' <<< "$CFG" | grep -q . && muere "el pool $NOM tiene open_basedir: no esta admitido (no se ha tocado nada)"
grep -qw '\.php' <<< "$(campo "$NOM" security.limit_extensions)" || muere "el pool $NOM no ejecuta .php (security.limit_extensions): no esta admitido"
if [ -d /run/systemd/system ]; then
	systemctl show -p ExecStart --value $SERVICIO | grep -qF -- "--fpm-config $CONF" || muere "$SERVICIO no arranca con $CONF: no se sabe que configuracion usa"
else
	pgrep -f "^php-fpm: master process \\($CONF\\)" > /dev/null || muere "no hay un $FPM en marcha con $CONF: arrancalo antes (service $SERVICIO start)"
fi
recarga() {   # SIGUSR2 vuelve a ejecutar PHP y su arranque
	if [ -d /run/systemd/system ]; then
		if systemctl show -p ExecReload $SERVICIO | grep -q USR2; then systemctl reload $SERVICIO; else systemctl restart $SERVICIO; fi
	else
		local pid; pid=$(pgrep -o -f "^php-fpm: master process \\($CONF\\)" || true)
		if [ -n "$pid" ]; then kill -USR2 "$pid"; else service $SERVICIO start > /dev/null 9>&-; fi
	fi
}
arrancado() { if [ -d /run/systemd/system ]; then systemctl is-active -q $SERVICIO; else pgrep -f "^php-fpm: master process \\($CONF\\)" > /dev/null; fi; }
# lo que responde el pool: «php=<version> ini=<php.ini> opmelt=<construccion|no>», o nada si la respuesta no es exactamente el JSON esperado
identidad() {
	local r; r=$($CLI -n "$AQUI/fcgi.php" "$SOCK" "$PRUEBA/estado.php" "${1:-5}" 2> /dev/null) || return 1
	$CLI -n -r '$j = json_decode(stream_get_contents(STDIN), true, 8, JSON_THROW_ON_ERROR); if (!is_array($j) || array_keys($j) !== ["sapi", "php", "ini", "opmelt"] || $j["sapi"] !== "fpm-fcgi") exit(1);
		printf("php=%s ini=%s opmelt=%s", $j["php"], $j["ini"], $j["opmelt"] ?? "no");' <<< "$r"
}
# espera <identidad>: hasta 30 s en total a que el pool responda exactamente eso
espera() {
	local fin=$(( $(date +%s) + 30 )) r= q
	while q=$(( fin - $(date +%s) )); [ $q -gt 0 ]; do
		r=$(identidad $(( q < 5 ? q : 5 ))) && [ "$r" = "$1" ] && return 0; sleep 0.5; done
	echo "ubuntu.sh: el pool respondio «${r:-nada}» y se esperaba «$1»" >&2; return 1
}
recupera() { if arrancado; then recarga; else echo "ubuntu.sh: $SERVICIO no estaba en marcha: lo arranco" >&2; if [ -d /run/systemd/system ]; then systemctl start $SERVICIO; else service $SERVICIO start > /dev/null 9>&-; fi; fi && espera "$ID0"; }
PRUEBA=$(mktemp -d /run/opmelt-prueba.XXXXXX); chmod 755 "$PRUEBA"
echo '<?php echo json_encode(["sapi" => PHP_SAPI, "php" => PHP_VERSION, "ini" => php_ini_loaded_file(), "opmelt" => function_exists("opmelt_info") ? opmelt_info()["construccion"] : null]);' > "$PRUEBA/estado.php"
chmod 644 "$PRUEBA/estado.php"
ID0=$(identidad 5) || muere "el pool $NOM ($SOCK) no responde a la pagina de prueba; revisa que $SERVICIO este en marcha (no se ha tocado nada)"
case "$ID0" in "php=$V."*" ini=$PHPINI opmelt="*) ;; *) muere "el pool $NOM responde «$ID0»: no es el PHP $V de $PHPINI (no se ha tocado nada)" ;; esac
PHPV=${ID0#php=}; PHPV=${PHPV%% *}
dice "pool $NOM ($SOCK): $ID0"

# --- respaldo de lo que hay ---
cuenta() { sha256sum "$1" | cut -d' ' -f1; }
anotado() { sed -n "s/^$1=//p" $ANOTA 2> /dev/null; }
existe() { [ -e "$1" ] || [ -L "$1" ]; }
guarda() {
	mkdir -m 700 $RESP $RESP/confd
	if existe "$SO"; then cp -a "$SO" $RESP/opmelt.so; fi
	if existe "$INI"; then cp -a "$INI" $RESP/opmelt.ini; fi
	if existe $ANOTA; then cp -a $ANOTA $RESP/instalado; fi
	local e; for e in $CONFD/*-opmelt.ini; do if existe "$e"; then cp -a "$e" $RESP/confd/; fi; done
	echo "$ID0" > $RESP/identidad
}
restaura() {
	local ok=0
	if existe $RESP/opmelt.so; then { cp -a $RESP/opmelt.so "$SO.nuevo" && mv -f "$SO.nuevo" "$SO"; } || ok=1; else rm -f "$SO" || ok=1; fi
	if existe $RESP/opmelt.ini; then cp -a $RESP/opmelt.ini "$INI" || ok=1; else rm -f "$INI" || ok=1; fi
	if [ -n "$MOVIDO" ]; then rm -f "$MOVIDO"; fi
	if existe $RESP/instalado; then cp -a $RESP/instalado $ANOTA || ok=1; else rm -f $ANOTA || ok=1; fi
	find $CONFD -maxdepth 1 -name '*-opmelt.ini' -delete || ok=1
	local e; for e in $RESP/confd/*; do if existe "$e"; then cp -a "$e" $CONFD/ || ok=1; fi; done   # uno a uno: «cp -a carpeta/.» copiaria tambien los permisos de la carpeta
	return $ok
}
# solo lo suyo: lo que no anoto este script (o un opmelt.so que cambio despues) no se toca
propio() {
	if existe "$SO"; then [ -f $ANOTA ] && [ -f "$SO" ] && ! [ -L "$SO" ] && [ "$(cuenta "$SO")" = "$(anotado so)" ] || muere "$SO no lo instalo este script, o cambio despues: no se toca (no se ha tocado nada)"; fi
	if existe "$INI" && ! [ -f $ANOTA ]; then muere "$INI no lo instalo este script: no se toca (no se ha tocado nada)"; fi
	local e; for e in $CONFD/*-opmelt.ini; do if existe "$e" && ! [ -f $ANOTA ]; then muere "$e no lo instalo este script: no se toca (no se ha tocado nada)"; fi; done
}

if [ $MODO = quita ]; then
	[ -f $ANOTA ] || muere "no hay instalacion anotada en $ANOTA"
	guarda; ESTADO=cambiando
	phpdismod -v $V -s fpm opmelt
	if [ -f "$INI" ]; then
		if [ "$(cuenta "$INI")" = "$(anotado ini)" ]; then rm -f "$INI"; else MOVIDO=$REG/opmelt.ini.cambiado-$(date +%Y%m%d%H%M%S); mv "$INI" "$MOVIDO"; fi
	fi
	recarga || muere "no se pudo recargar $SERVICIO sin Opmelt"
	espera "php=$PHPV ini=$PHPINI opmelt=no" || muere "el pool no respondio sin Opmelt"
	ESTADO=hecho; rm -rf $RESP
	if [ -f "$SO" ] && [ "$(cuenta "$SO")" = "$(anotado so)" ]; then rm -f "$SO"; elif existe "$SO"; then echo "aviso: $SO no es el que se instalo; no se borra"; fi
	rm -f $ANOTA; [ -n "$MOVIDO" ] && echo "opmelt.ini tenia cambios: guardado en $MOVIDO"
	dice "Opmelt quitado de $SERVICIO (el pool responde sin Opmelt)"; exit 0
fi

# --- instalar ---
command -v phpize$V > /dev/null || muere "falta phpize$V: apt install php$V-dev"
[ -f "$EXT/nativo.c" ] || muere "no encuentro $EXT/nativo.c"
propio
I=$($FPM -i 2> /dev/null) || muere "$FPM -i falla"
grep -q 'Thread Safety => disabled' <<< "$I" || muere "$FPM tiene hilos (ZTS): Opmelt necesita NTS"
grep -qE '^opcache.enable => On' <<< "$I" || echo "aviso: opcache.enable esta apagado en FPM: Opmelt no hara nada"
grep -E '^opcache.file_cache => ' <<< "$I" | grep -qv 'no value' && echo "aviso: opcache.file_cache esta encendido: Opmelt se apagara"
J=$(sed -nE 's/^opcache\.jit => (.*) => .*/\1/p' <<< "$I"); B=$(sed -nE 's/^opcache\.jit_buffer_size => (.*) => .*/\1/p' <<< "$I")
case "$J" in ""|disable|off|0|"no value") ;; *) [ "$B" != 0 ] && echo "aviso: el JIT de opcache esta encendido: Opmelt se apagara" ;; esac
VERSION=$(sed -n 's/^#define OPMELT_VERSION "\(.*\)"/\1/p' "$EXT/nativo.c")
MARCA=$(date +%Y%m%d%H%M%S)-$$
T=$(mktemp -d)
dice "compilo la extension (PHP $PHPV)"
cp "$EXT"/*.c "$EXT"/*.h "$EXT"/config.m4 "$T"/
sed -i "s|^# define OPMELT_CONSTRUCCION \"local\"|# define OPMELT_CONSTRUCCION \"$MARCA\"|" "$T/nativo.c"
grep -q "\"$MARCA\"" "$T/nativo.c" || muere "no pude marcar la construccion"
( cd "$T" && phpize$V > fase.log 2>&1 && ./configure --with-php-config=php-config$V >> fase.log 2>&1 && make >> fase.log 2>&1 ) || { tail -20 "$T/fase.log" >&2; muere "no compila (detalle arriba; no se ha tocado nada)"; }
[ -f "$T/modules/opmelt.so" ] || muere "no se genero opmelt.so"

guarda; ESTADO=cambiando
# Solo para probar el instalador (OPMELT_FALLA): antes = estropea el .so recien puesto; anota = falla de verdad al escribir el registro;
# pausa = se para 20 s tras poner el .so (para interrumpirlo); despues = espera una construccion que no llegara; parado = FPM cae tras recargar.
F=${OPMELT_FALLA:-}
dice "instalo $SO"
install -o root -g root -m 644 "$T/modules/opmelt.so" "$SO.nuevo" && mv -f "$SO.nuevo" "$SO"   # renombrar: los procesos en marcha siguen con el anterior
[ "$F" = antes ] && : > "$SO"; [ "$F" = pausa ] && { sleep 20 9>&- & wait $!; }   # wait: la senal se atiende sin esperar al sleep
cat > "$T/plantilla.ini" << 'F'
; priority=20
; Opmelt: https://github.com/NeloEH/opmelt
zend_extension=opmelt.so
; Biblioteca nativa (opcional; ruta absoluta, de root y sin escritura para grupo ni otros):
;opmelt.lib=/ruta/biblioteca.so
F
existe "$INI" || install -o root -g root -m 644 "$T/plantilla.ini" "$INI"   # si ya existe, se respetan sus ajustes
phpenmod -v $V -s fpm opmelt
M=$($FPM -m 2>&1) || true
if ! grep -qx opmelt <<< "$M" || grep -qi 'opmelt:\|failed loading' <<< "$M" || ! $FPM -t > /dev/null 2>&1 || ! grep -q "$MARCA" <<< "$($FPM -i 2> /dev/null)"; then
	echo "$M" | grep -i 'opmelt\|fail\|error' >&2 || true; muere "$FPM no carga la extension nueva; no se recargo nada"
fi
[ "$F" = anota ] && mkdir "$ANOTA.nuevo"
{ echo "version=$VERSION"; echo "construccion=$MARCA"; echo "php=$V"; echo "so=$(cuenta "$SO")"; echo "ini=$(cuenta "$T/plantilla.ini")"; } > "$ANOTA.nuevo"
mv -f "$ANOTA.nuevo" $ANOTA
dice "recargo $SERVICIO"
recarga || muere "no se pudo recargar $SERVICIO"
[ "$F" = parado ] && { sleep 1; if [ -d /run/systemd/system ]; then systemctl stop $SERVICIO; else P=$(pgrep -o -f "^php-fpm: master process \\($CONF\\)"); H=$(pgrep -P "$P"); kill -9 "$P" $H; fi; sleep 1; }   # con systemd, matarlo no basta: lo vuelve a arrancar
ESPERA=$MARCA; [ "$F" = despues ] && ESPERA=no-llegara
espera "php=$PHPV ini=$PHPINI opmelt=$ESPERA" || muere "la construccion nueva no respondio"
ESTADO=hecho; rm -rf $RESP
dice "Opmelt $VERSION ($MARCA) instalado en $SERVICIO; el pool $NOM responde con el (para quitarlo: $0 --quita)"
