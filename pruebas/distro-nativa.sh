#!/bin/bash
# pruebas/distro-nativa.sh <contenedor> [taller]: ejecuta funciones nativas con el PHP de los paquetes de una distribucion (Ubuntu, Debian) y compara su salida con ese PHP sin Opmelt.
#   En <contenedor> compila la extension aparte (no toca la instalada), graba el volcado de efectos.php, revision.php, llamadas.php y tres de general/ y guarda su salida sin Opmelt.
#   En el taller el recompilador saca el C (con la version en registros); gcc lo compila de vuelta en <contenedor>, con las cabeceras de su PHP. Despues ejecuta cada script con la
#   biblioteca y exige: misma salida (con avisos y errores), biblioteca activa y funciones enlazadas. Con OPcache apagado, misma salida; con Xdebug (un
#   observador de Zend), rechazo con su motivo. En FPM, con la configuracion de errores de la distribucion: el aviso de una biblioteca que no existe llega
#   al registro de FPM (con systemd, al diario), y con la biblioteca las paginas salen iguales. Se lanza desde Git Bash; al acabar borra lo suyo (y recarga FPM sin Opmelt).
set -uo pipefail
C=$1; TL=${2:-drupal-nativo-taller-1}; export MSYS_NO_PATHCONV=1
H=$(mktemp -d); command -v cygpath > /dev/null && H=$(cygpath -m "$H")   # docker cp es de Windows: necesita C:/...
# al salir, tambien si algo falla: quita lo suyo y, si FPM llego a cargar Opmelt, lo recarga sin el
limpia() { docker exec $C bash -c 'K=/etc/php/8.5/fpm/conf.d/99-distro-nativa.ini; CONF=/etc/php/8.5/fpm/php-fpm.conf
	if [ -e $K ]; then rm -f $K; if [ -d /run/systemd/system ]; then systemctl reload php8.5-fpm; else kill -USR2 $(pgrep -o -f "^php-fpm: master process \\($CONF\\)"); fi; sleep 2; fi
	rm -rf /tmp/dn /opt/opmelt-dn'; docker exec $TL rm -rf /tmp/dn; rm -rf "$H"; }
trap limpia EXIT
ex() { docker exec "$@"; }
ex $C bash -c 'set -e; rm -rf /tmp/dn /opt/opmelt-dn; mkdir -p /tmp/dn/ext /tmp/dn/xd /opt/opmelt-dn; (cd /tmp/dn/xd && apt-get download -q php8.5-xdebug > /dev/null 2>&1 && dpkg -x php8.5-xdebug_*.deb .) || echo "sin xdebug"; chmod 755 /opt/opmelt-dn; cp /opmelt/ext/*.c /opmelt/ext/*.h /opmelt/ext/config.m4 /tmp/dn/ext/
	cd /tmp/dn/ext && { phpize8.5 && ./configure --with-php-config=php-config8.5 && make; } > fase.log 2>&1 || { tail fase.log; exit 1; }
	cat > /tmp/dn/info.php << "F"
<?php (function () { $i = opmelt_info(); file_put_contents("/tmp/dn/info-" . basename($_SERVER["SCRIPT_FILENAME"]), json_encode(["activo" => $i["activo"], "enlazadas" => $i["enlazadas"], "funciones" => $i["funciones_en_biblioteca"], "php" => $i["php"], "motivo" => $i["apagado_por"] ?? ""])); })();
F
	O="-d opcache.enable_cli=1 -d opcache.file_update_protection=0"
	for f in efectos revision llamadas general/bordes general/metodos general/cierre; do
		php8.5 $O /opmelt/pruebas/$f.php > /tmp/dn/${f##*/}.0 2>&1 || true   # cierre.php acaba con un error a proposito
		php8.5 $O -d zend_extension=/tmp/dn/ext/modules/opmelt.so -d opmelt.graba=/tmp/dn/v.vol /opmelt/pruebas/$f.php > /dev/null 2>&1 || true
	done; ls -la /tmp/dn/v.vol | awk "{print \"volcado:\", \$5, \"bytes\"}"' || { echo "distro-nativa: falla al grabar en $C"; exit 1; }
docker cp $C:/tmp/dn/v.vol "$H/v.vol" > /dev/null && ex $TL mkdir -p /tmp/dn && docker cp "$H/v.vol" $TL:/tmp/dn/v.vol > /dev/null
ex $TL bash -c 'set -e; cd /tmp/dn; /obra/recomp/target/release/recomp v.vol /usr/local/include/php/Zend/zend_vm_opcodes.h c --registros --todas > recomp.log 2>&1 || { tail recomp.log; exit 1; }
	cp /trabajo/recomp/rt.h /trabajo/recomp/rt.c /trabajo/ext/nativo.h c/; tar -czf c.tgz c; grep -m1 -i funciones recomp.log || true' || { echo "distro-nativa: falla el recompilador"; exit 1; }
docker cp $TL:/tmp/dn/c.tgz "$H/c.tgz" > /dev/null && docker cp "$H/c.tgz" $C:/tmp/dn/c.tgz > /dev/null
ex $C bash -c 'set -e; cd /tmp/dn && tar -xzf c.tgz && cd c; I=$(php-config8.5 --includes)
	CF="-O2 -fPIC -w -Werror=implicit-function-declaration -fno-stack-protector -fno-plt -fno-gcse -falign-functions=16 -fno-align-jumps -fno-align-loops -fno-align-labels -fvisibility=hidden -fno-semantic-interposition -g0"
	for x in t[0-9]*.c rt.c; do gcc $CF $I -I. -c $x -o $x.o; done; gcc -O2 -fPIC $I -I. -c tabla.c -o tabla.o
	gcc -shared -nodefaultlibs -o /opt/opmelt-dn/lib.so t[0-9]*.o rt.c.o tabla.o; chmod 644 /opt/opmelt-dn/lib.so; echo "biblioteca: $(stat -c %s /opt/opmelt-dn/lib.so) bytes, PHP $(php8.5 -r "echo PHP_VERSION;")"' || { echo "distro-nativa: no compila en $C"; exit 1; }
mal=0; ex $C bash -c 'O="-d opcache.enable_cli=1 -d opcache.file_update_protection=0 -d zend_extension=/tmp/dn/ext/modules/opmelt.so -d opmelt.lib=/opt/opmelt-dn/lib.so -d auto_append_file=/tmp/dn/info.php"; mal=0
	for g in efectos revision llamadas general/bordes general/metodos general/cierre; do f=${g##*/}
		php8.5 $O /opmelt/pruebas/$g.php > /tmp/dn/$f.b 2>&1; i=$(cat /tmp/dn/info-$f.php 2> /dev/null)
		[ $f = cierre ] && i="\"activo\":true (acaba con un error a proposito: solo se compara la salida)"
		if cmp -s /tmp/dn/$f.0 /tmp/dn/$f.b && [[ "$i" == *"\"activo\":true"* ]] && ! [[ "$i" == *"\"enlazadas\":0,"* ]]; then echo "bien  $f: misma salida ($(wc -l < /tmp/dn/$f.b) lineas) $i"
		else echo "MAL   $f: $i"; diff /tmp/dn/$f.0 /tmp/dn/$f.b | head -5; mal=1; fi
	done
	# OPcache apagado: la biblioteca no se usa y la salida no cambia
	for f in efectos revision; do php8.5 ${O/opcache.enable_cli=1/opcache.enable_cli=0} /opmelt/pruebas/$f.php > /tmp/dn/$f.c 2>&1
		cmp -s /tmp/dn/$f.0 /tmp/dn/$f.c && echo "bien  $f con OPcache apagado: misma salida $(cat /tmp/dn/info-$f.php)" || { echo "MAL   $f con OPcache apagado"; diff /tmp/dn/$f.0 /tmp/dn/$f.c | head -5; mal=1; }; done
	# un observador de Zend (Xdebug, sacado del paquete sin instalarlo): se niega con su motivo
	X=$(find /tmp/dn/xd -name xdebug.so 2> /dev/null | head -1)
	if [ -n "$X" ]; then php8.5 -d zend_extension=$X -d xdebug.mode=develop $O /opmelt/pruebas/revision.php > /dev/null 2> /tmp/dn/xd.err; i=$(cat /tmp/dn/info-revision.php)
		[[ "$i" == *"observador"* && "$i" == *"\"activo\":false"* ]] && echo "bien  con Xdebug: $i" || { echo "MAL   con Xdebug: $i"; mal=1; }
	else echo "MAL   no hay xdebug.so para probar el observador"; mal=1; fi
	exit $mal' || mal=1
# en FPM, con la configuracion de errores de la distribucion: el aviso de arranque va al registro y las paginas salen igual con la biblioteca
ex $C bash -c 'S=/run/php/php8.5-fpm.sock; L=/var/log/php8.5-fpm.log; K=/etc/php/8.5/fpm/conf.d/99-distro-nativa.ini; mal=0; CONF=/etc/php/8.5/fpm/php-fpm.conf
	rec() { if [ -d /run/systemd/system ]; then systemctl reload php8.5-fpm; else kill -USR2 $(pgrep -o -f "^php-fpm: master process \\($CONF\\)"); fi; sleep 2; }
	pide() { php8.5 -n /opmelt/instala/fcgi.php $S "$1" 10; }
	echo "<?php echo json_encode(array_intersect_key(opmelt_info(), [\"activo\" => 0, \"enlazadas\" => 0, \"apagado_por\" => 0]));" > /tmp/dn/i.php; chmod 644 /tmp/dn/i.php
	for f in efectos revision llamadas; do pide /opmelt/pruebas/$f.php > /tmp/dn/f-$f.0 2>&1; done
	# con systemd el maestro no se separa (--nodaemonize) y su salida de errores va al diario; sin systemd, al registro de FPM
	desde() { if [ -d /run/systemd/system ]; then journalctl -u php8.5-fpm --since "@$1" --no-pager -q; else tail -n +$(($2 + 1)) $L; fi; }
	D=$([ -d /run/systemd/system ] && echo "el diario de systemd" || echo $L)
	printf "zend_extension=/tmp/dn/ext/modules/opmelt.so\nopmelt.lib=/opt/opmelt-dn/no-existe.so\n" > $K; n=$(wc -l < $L); t=$(date +%s); rec
	desde $t $n | grep -q "opmelt: no existe /opt/opmelt-dn/no-existe.so" && echo "bien  FPM: el aviso de arranque llega ($D, $(php8.5 -r "echo ini_get(\"display_startup_errors\") ? \"display_startup_errors On\" : \"display_startup_errors Off\";"))" || { echo "MAL   FPM: sin aviso en $D"; desde $t $n | tail -3; mal=1; }
	[[ "$(pide /tmp/dn/i.php)" == *"no existe"* ]] && echo "bien  FPM: opmelt_info dice el motivo" || { echo "MAL   FPM: $(pide /tmp/dn/i.php)"; mal=1; }
	printf "zend_extension=/tmp/dn/ext/modules/opmelt.so\nopmelt.lib=/opt/opmelt-dn/lib.so\n" > $K; rec
	for f in efectos revision llamadas; do pide /opmelt/pruebas/$f.php > /tmp/dn/f-$f.b 2>&1
		cmp -s /tmp/dn/f-$f.0 /tmp/dn/f-$f.b && echo "bien  FPM $f: misma pagina ($(wc -c < /tmp/dn/f-$f.b) bytes)" || { echo "MAL   FPM $f"; diff /tmp/dn/f-$f.0 /tmp/dn/f-$f.b | head -5; mal=1; }; done
	i=$(pide /tmp/dn/i.php); [[ "$i" == *"\"activo\":true"* && "$i" != *"\"enlazadas\":0"* ]] && echo "bien  FPM: biblioteca activa $i" || { echo "MAL   FPM: $i"; mal=1; }
	echo "<?php echo function_exists(\"opmelt_info\") ? \"con\" : \"sin\";" > /tmp/dn/e.php; chmod 644 /tmp/dn/e.php
	rm -f $K; rec; [ "$(pide /tmp/dn/e.php)" = sin ] && echo "bien  FPM: quitado, vuelve a PHP sin Opmelt" || { echo "MAL   FPM tras quitar: $(pide /tmp/dn/e.php 2>&1)"; mal=1; }
	exit $mal' || mal=1
[ $mal = 0 ] && echo "distro-nativa: todo bien en $C" || { echo "distro-nativa: hay fallos en $C"; exit 1; }
