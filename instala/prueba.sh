#!/bin/bash
# instala/prueba.sh: prueba ubuntu.sh dentro de un contenedor desechable de Ubuntu o Debian que ya tiene php8.5-fpm, php8.5-cli y php8.5-dev, con o sin systemd.
#   Instala, repite, falla de verdad despues del respaldo (al escribir el registro, con el .so roto, sin la construccion nueva, con FPM caido), se
#   interrumpe con SIGTERM a mitad, se niega con archivos ajenos o cambiados, con un pool que no existe, con chroot, con open_basedir y con FPM parado,
#   elige el pool pedido en un archivo con varios, conserva un archivo normal en conf.d, quita, y compara /etc/php, el directorio de extensiones y
#   /var/lib/opmelt con lo de antes (contenido, permisos, dueno y enlaces). Termina con error si algo no sale como se espera. No es para un servidor de verdad.
set -uo pipefail
V=${PHP:-8.5}; AQUI=$(cd "$(dirname "$0")" && pwd); I="bash $AQUI/ubuntu.sh --php $V"; ETC=/etc/php/$V; CONF=$ETC/fpm/php-fpm.conf; WWW=$ETC/fpm/pool.d/www.conf
EXTDIR=$(php$V -r 'echo ini_get("extension_dir");'); SO=$EXTDIR/opmelt.so; SD=$([ -d /run/systemd/system ] && echo systemd || echo "sin systemd")
foto() { find /etc/php "$EXTDIR" /var/lib/opmelt 2> /dev/null | sort | while read -r f; do printf '%s %s %s %s\n' "$f" "$(stat -c '%a %U %F' "$f")" "$(readlink "$f")" "$( [ -f "$f" ] && ! [ -L "$f" ] && sha256sum < "$f" | cut -c1-16)"; done; }
mal=0; bien() { echo "bien  $*"; }; fallo() { echo "MAL   $*"; mal=1; }
servicio() { if [ -d /run/systemd/system ]; then systemctl $1 php$V-fpm; else service php$V-fpm $1 > /dev/null; fi; }
recarga() { if [ -d /run/systemd/system ]; then systemctl reload php$V-fpm; else kill -USR2 "$(pgrep -o -f "^php-fpm: master process \\($CONF\\)")"; fi; sleep 1; }
pagina() { php$V -n "$AQUI/fcgi.php" "${2:-/run/php/php$V-fpm.sock}" "$1" 3; }
igual() { [ "$(foto)" = "$1" ] && bien "$2" || { fallo "$2"; diff <(echo "$1") <(foto) | head; }; }
# ejecuta <log> <falla> [opciones]: el instalador, que tiene que fallar; despues todo como antes y responde la construccion anterior
falla() { local l=$1 f=$2; shift 2; OPMELT_FALLA=$f $I "$@" > $l 2>&1 && { fallo "falla «$f» no detectada"; cat $l; return; }
	grep -q 'vuelve a estar lo de antes (comprobado' $l || { fallo "falla «$f»: no confirma la vuelta"; cat $l; }
	igual "$B" "falla «$f»: todo como antes"; [ "$(pagina $E/e.php)" = "$M2" ] && bien "falla «$f»: responde la construccion anterior" || fallo "falla «$f»: responde $(pagina $E/e.php)"; }
arrancado() { pgrep -f "^php-fpm: master process \\($CONF\\)" > /dev/null; }
arrancado || servicio start; sleep 1
D=$(mktemp -d /run/pagina.XXXX); chmod 755 $D
echo '<?php $a = []; for ($i = 0; $i < 1000; $i++) $a["k$i"] = str_repeat("x", $i % 7) . $i; ksort($a); echo md5(serialize($a)), " ", count($a), " ", PHP_VERSION;' > $D/p.php; chmod 644 $D/p.php
E=$(mktemp -d /run/estado.XXXX); chmod 755 $E; echo '<?php echo function_exists("opmelt_info") ? opmelt_info()["construccion"] : "sin";' > $E/e.php; chmod 644 $E/e.php
echo "== $(. /etc/os-release; echo $PRETTY_NAME), $SD, PHP $(php$V -r 'echo PHP_VERSION;')"
P0=$(pagina $D/p.php); A=$(foto)

# --- negativas sin tocar nada ---
servicio stop; sleep 1
$I > /tmp/n1.log 2>&1 && fallo "con FPM parado no se niega" || { grep -q 'no se ha tocado nada\|arrancalo antes' /tmp/n1.log && igual "$A" "FPM parado: se niega sin tocar nada" || { fallo "FPM parado"; cat /tmp/n1.log; }; }
servicio start; sleep 1
$I --pool no-existe > /tmp/n2.log 2>&1 && fallo "pool inexistente aceptado" || { grep -q 'no existe el pool' /tmp/n2.log && igual "$A" "pool inexistente: se niega sin tocar nada" || { fallo "pool inexistente"; cat /tmp/n2.log; }; }
cp -a $WWW /tmp/www.conf.orig; mkdir -p /srv/jaula
printf '[jaula]\nuser = www-data\ngroup = www-data\nlisten = /run/php/jaula.sock\npm = static\npm.max_children = 1\nchroot = /srv/jaula\n[base]\nuser = www-data\ngroup = www-data\nlisten = /run/php/base.sock\npm = static\npm.max_children = 1\nphp_admin_value[open_basedir] = /srv\n' >> $WWW
$I --pool jaula > /tmp/n3.log 2>&1 && fallo "pool con chroot aceptado" || { grep -q 'usa chroot' /tmp/n3.log && bien "pool con chroot: se niega" || { fallo "chroot"; cat /tmp/n3.log; }; }
$I --pool base > /tmp/n4.log 2>&1 && fallo "pool con open_basedir aceptado" || { grep -q 'open_basedir' /tmp/n4.log && bien "pool con open_basedir: se niega" || { fallo "open_basedir"; cat /tmp/n4.log; }; }
cp -a /tmp/www.conf.orig $WWW; rmdir /srv/jaula; igual "$A" "tras las negativas, todo como antes"
cp /bin/true $SO; chmod 644 $SO; F1=$(foto)
$I > /tmp/n5.log 2>&1 && fallo "opmelt.so ajeno aceptado" || { grep -q 'no lo instalo este script' /tmp/n5.log && igual "$F1" "opmelt.so ajeno: se niega y no lo toca" || { fallo "so ajeno"; cat /tmp/n5.log; }; }
rm -f $SO

# --- instalar y repetir ---
$I > /tmp/i1.log 2>&1 && grep -q 'responde con el' /tmp/i1.log && bien "instala: $(grep 'responde con el' /tmp/i1.log)" || { fallo "instala"; cat /tmp/i1.log; }
[ "$(pagina $D/p.php)" = "$P0" ] && bien "misma pagina con Opmelt" || fallo "la pagina cambia con Opmelt"
M1=$(sed -n 's/^construccion=//p' /var/lib/opmelt/instalado)
$I > /tmp/i2.log 2>&1 && M2=$(sed -n 's/^construccion=//p' /var/lib/opmelt/instalado) && [ "$M1" != "$M2" ] && grep -q "$M2" /tmp/i2.log && bien "repetir instala la construccion nueva" || { fallo "repetir"; cat /tmp/i2.log; }
[ "$(find $ETC/fpm/conf.d -name '*opmelt*' | wc -l)" = 1 ] && bien "un solo enlace en conf.d" || fallo "enlaces duplicados"
cp -a $SO /tmp/opmelt.so.bueno; cp -a $SO $SO.t; echo >> $SO.t; mv -f $SO.t $SO; F2=$(foto)   # renombrando: escribir encima del que FPM tiene cargado lo tumba
$I > /tmp/n6.log 2>&1 && fallo "opmelt.so cambiado aceptado" || { grep -q 'cambio despues' /tmp/n6.log && igual "$F2" "opmelt.so cambiado: se niega y no lo toca" || { fallo "so cambiado"; cat /tmp/n6.log; }; }
cp -a /tmp/opmelt.so.bueno $SO.t; mv -f $SO.t $SO

# --- fallos despues del respaldo: todo vuelve, comprobado ---
B=$(foto)
falla /tmp/f1.log antes; falla /tmp/f2.log anota; falla /tmp/f3.log despues; falla /tmp/f4.log parado
grep -q 'no estaba en marcha: lo arranco' /tmp/f4.log && bien "FPM caido: lo vuelve a arrancar" || fallo "FPM caido: no dice que lo arranca"
OPMELT_FALLA=pausa $I > /tmp/f5.log 2>&1 & J=$!
for k in $(seq 100); do grep -q '== instalo' /tmp/f5.log && break; sleep 0.2; done; sleep 0.5; kill -TERM $J; wait $J; r=$?
[ $r = 143 ] && grep -q 'vuelve a estar lo de antes (comprobado' /tmp/f5.log && bien "interrumpido con SIGTERM: sale con 143 y confirma la vuelta" || { fallo "interrupcion ($r)"; cat /tmp/f5.log; }
igual "$B" "interrumpido: todo como antes"
# un archivo normal (no enlace) en conf.d, puesto a mano: tras un fallo sigue igual
C=$(find $ETC/fpm/conf.d -name '*opmelt.ini'); L=$(readlink "$C"); cp --remove-destination "$(readlink -f "$C")" "$C"; B=$(foto)
falla /tmp/f6.log despues
rm "$C"; ln -s "$L" "$C"   # vuelve el enlace, como lo deja phpenmod
( flock 9; sleep 3 ) 9>> /run/lock/opmelt-instala.lock & sleep 0.5
$I > /tmp/i5.log 2>&1; grep -q 'otro ubuntu.sh' /tmp/i5.log && bien "dos instaladores a la vez: el segundo se niega" || fallo "cerrojo"; wait
[ -f /run/lock/opmelt-instala.lock ] && bien "el cerrojo sigue en su sitio" || fallo "se borro el cerrojo"

# --- un archivo con varios pools: comprueba el pedido ---
printf '[otro]\nuser = www-data\ngroup = www-data\nlisten = /run/php/otro.sock\npm = static\npm.max_children = 1\n' >> $WWW; recarga
$I --pool otro > /tmp/p1.log 2>&1 && grep -q 'pool otro (/run/php/otro.sock)' /tmp/p1.log && grep -q 'el pool otro responde con el' /tmp/p1.log && bien "varios pools en un archivo: comprueba el pedido (otro)" || { fallo "pool otro"; cat /tmp/p1.log; }
[ "$(pagina $E/e.php /run/php/otro.sock)" = "$(sed -n 's/^construccion=//p' /var/lib/opmelt/instalado)" ] && bien "el pool otro responde la construccion nueva" || fallo "pool otro: $(pagina $E/e.php /run/php/otro.sock)"
cp -a /tmp/www.conf.orig $WWW; recarga

# --- quitar ---
$I --quita > /tmp/q.log 2>&1 && grep -q 'responde sin Opmelt' /tmp/q.log && bien "quita" || { fallo "quita"; cat /tmp/q.log; }
igual "$A" "tras quitar, /etc/php, las extensiones y /var/lib/opmelt como antes"
[ "$(pagina $D/p.php)" = "$P0" ] && bien "misma pagina tras quitar" || fallo "pagina tras quitar"
[ "$(pagina $E/e.php)" = sin ] && bien "tras quitar responde sin Opmelt" || fallo "tras quitar responde $(pagina $E/e.php)"
rm -rf $D $E /tmp/opmelt.so.bueno /tmp/www.conf.orig
[ $mal = 0 ] && echo "prueba.sh: todo bien" || { echo "prueba.sh: hay fallos"; exit 1; }
