#!/bin/bash
# motor.sh <nombre> : PHP 8.5.13 ajustado con el perfil real de los sitios, para FPM_BASE / FPM_JIT / FPM_NATIVO de sirve.sh. Deja /obra/motor/fpm-<nombre>.
# El perfil se guarda en /obra/motor/<nombre>/perfil.tar; con DESDE=<nombre> se reutiliza esa carpeta y su perfil para compilar otra variante.
# Variables: LTO=1 (optimiza todo el codigo junto), PIE=1 (codigo reubicable, como la imagen oficial), OPT (-O2), EXTRA (mas opciones de gcc), OPT2 (opciones solo de la compilacion final), CLI=1 (tambien el PHP de consola: php-<nombre>), ENTRENA (lista de rutas; por defecto rutas.txt), LIB (biblioteca nativa cargada mientras se toma el perfil)
set -e
unset PHP_CFLAGS PHP_CPPFLAGS PHP_LDFLAGS   # la imagen oficial impone aqui el codigo reubicable
N=$1; D=/obra/motor/${DESDE:-$N}; OPT=${OPT:--O2}; M=/obra/motor
[ -n "$DESDE" ] && [ -n "$PIE$EXTRA" -o "$OPT" != -O2 ] && { echo "PIE, OPT y EXTRA no cambian una carpeta ya configurada: usa un nombre nuevo, u OPT2"; exit 1; }
if [ ! -f $D/Makefile ]; then
 apt-get install -y -qq gdb libargon2-dev libcurl4-openssl-dev libonig-dev libreadline-dev libsodium-dev libsqlite3-dev libssl-dev libxml2-dev zlib1g-dev bison re2c >/dev/null 2>&1
 mkdir -p $D; tar xf /usr/src/php.tar.xz -C $D --strip-components=1; cd $D
 F="$OPT -fstack-protector-strong -D_LARGEFILE_SOURCE -D_FILE_OFFSET_BITS=64 $EXTRA"; L="-Wl,-O1"; P=
 if [ -n "$PIE" ]; then F="$F -fpic -fpie"; L="$L -pie"; P=--with-pic; else F="$F -fno-pie"; L="$L -no-pie"; fi
 CFLAGS="$F" LDFLAGS="$L" PHP_UNAME="Linux - Docker" PHP_BUILD_PROVIDER="https://github.com/docker-library/php" ./configure --build=x86_64-linux-gnu --prefix=$M/inst --with-config-file-path=/usr/local/etc/php --with-config-file-scan-dir=/usr/local/etc/php/conf.d --enable-option-checking=fatal --with-mhash $P --enable-mbstring --enable-mysqlnd --with-password-argon2 --with-sodium=shared --with-pdo-sqlite=/usr --with-sqlite3=/usr --with-curl --with-iconv --with-openssl --with-readline --with-zlib --disable-phpdbg --with-pear --with-libdir=lib/x86_64-linux-gnu --disable-cgi --enable-fpm --with-fpm-user=www-data --with-fpm-group=www-data > $M/$N-conf.log 2>&1
 # Los registros globales de la maquina virtual (r14, r15) no se llevan bien con LTO: esos dos archivos se compilan aparte.
 printf 'Zend/zend_execute.lo: CFLAGS_CLEAN += -fno-lto\next/opcache/jit/zend_jit_vm_helpers.lo: CFLAGS_CLEAN += -fno-lto\n' >> Makefile
fi
cd $D
if [ -z "$DESDE" ]; then
make prof-clean >/dev/null 2>&1 || true; find . -name '*.gcda' -delete
make -j12 sapi/fpm/php-fpm PROF_FLAGS=-fprofile-generate > $M/$N-1.log 2>&1 || { tail -5 $M/$N-1.log | cut -c1-300; exit 1; }
if [ -n "$LIB" ]; then FPM_NATIVO=$D/sapi/fpm/php-fpm; S=nativo; M1=8602; else FPM_BASE=$D/sapi/fpm/php-fpm; S=base; M1=8601; fi; export FPM_NATIVO FPM_BASE
USUARIO=root HIJOS=1 bash /trabajo/docker/sirve.sh nativo 2>/dev/null; sleep 3
# cada respuesta del entrenamiento queda en <nombre>-entrena.txt (vuelta, puerto, ruta, codigo HTTP, salida de curl, destino de la redireccion o -). Se para si curl falla (tambien a mitad
# del cuerpo), si hay un 5xx, si una ruta cambia de codigo entre vueltas o si falta alguna respuesta (que cada codigo sea el del PHP oficial lo
# comprueba quien usa el motor: compararlas con pruebas/compara.py, que no sigue las redirecciones)
for k in 1 2 3 4; do mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; while read p r; do c=$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "localhost:$((p+M1-8601))$r") && x=0 || x=$?; u=${c#* }; echo "$k $p $r ${c%% *} $x ${u:--}" | sed 's/localhost:86[0-9][0-9]/HOST/'; done < ${ENTRENA:-/trabajo/pruebas/rutas.txt}; done > $M/$N-entrena.txt
awk '{print $4}' $M/$N-entrena.txt | sort | uniq -c | tr '\n' ' '; echo
awk -v n=$((4 * $(grep -c . ${ENTRENA:-/trabajo/pruebas/rutas.txt}))) '$5 != 0 || $4 == "000" || $4 >= 500 {m=1; print "entrenamiento: fallo en", $0}
	{ if (($2 " " $3) in c && c[$2 " " $3] != $4) {m=1; print "entrenamiento: codigo distinto entre vueltas en", $0}; c[$2 " " $3] = $4 } END {if (NR != n) {m=1; print "entrenamiento:", NR, "respuestas de", n}; exit m}' $M/$N-entrena.txt || { kill $(cat /run/$S.pid) 2>/dev/null; exit 1; }
h=$(cat /run/$S.pid); t=$(cat /proc/$h/task/$h/children | tr -d ' ')
# El hijo termina sin escribir sus contadores: se los pedimos con gdb, y se guardan aparte para que el proceso padre no los mezcle.
find . -name '*.gcda' -delete; gdb -p $t -batch -ex 'call (void)__gcov_dump()' >/tmp/gdb.txt 2>&1 && gx=0 || gx=$?
find . -name '*.gcda' | tar cf /tmp/gcda.tar -T -; kill -9 $h $t; sleep 1; cp /tmp/gcda.tar perfil.tar; tar xf perfil.tar
cp /tmp/gdb.txt $M/$N-gdb.txt
# el perfil tiene que estar completo y con actividad: gdb sin errores, un .gcda por cada objeto compilado con contadores (los que llaman a __gcov_init;
# libtool compila cada uno dos veces, dentro y fuera de .libs, y se cuenta una; la lista queda en <nombre>-perfiles.txt) y zend_hash con sum_max > 0
r=$(gcov-dump $(find Zend -name '*zend_hash.gcda' | head -1) | grep SUMMARY); echo "$r"
find . -name '*.o' | while read -r o; do nm "$o" 2>/dev/null | grep -q ' U __gcov_init$' && echo "${o%.o}.gcda"; done | sed 's#/\.libs/#/#' | sort -u > /tmp/esperados.txt; find . -name '*.gcda' | sed 's#/\.libs/#/#' | sort -u > /tmp/hechos.txt
{ echo "esperados $(wc -l < /tmp/esperados.txt), hechos $(wc -l < /tmp/hechos.txt)"; echo "faltan:"; comm -23 /tmp/esperados.txt /tmp/hechos.txt; echo "sobran:"; comm -13 /tmp/esperados.txt /tmp/hechos.txt; } > $M/$N-perfiles.txt; head -1 $M/$N-perfiles.txt
[ $gx = 0 ] && ! grep -qiE "error|cannot|no symbol" $M/$N-gdb.txt || { echo "perfil: gdb fallo ($gx)"; cat $M/$N-gdb.txt; exit 1; }
[ -s /tmp/esperados.txt ] && [ -z "$(comm -23 /tmp/esperados.txt /tmp/hechos.txt)" ] && echo "$r" | grep -qE "sum_max=[1-9]" || { echo "perfil incompleto o sin actividad"; cat $M/$N-perfiles.txt; exit 1; }
fi
find . -name "*.gcda" -delete; tar xf perfil.tar
make prof-clean >/dev/null 2>&1 || true
make -j12 sapi/fpm/php-fpm PROF_FLAGS="-fprofile-use -fprofile-correction -Wno-missing-profile ${LTO:+-flto=12} $OPT2" > $M/$N-2.log 2>&1 || { tail -5 $M/$N-2.log | cut -c1-300; exit 1; }
cp sapi/fpm/php-fpm $M/fpm-$N.n; mv -f $M/fpm-$N.n $M/fpm-$N; ls -la $M/fpm-$N; $M/fpm-$N -v | head -1
d=$(php-config --extension-dir); mkdir -p $M/inst/lib/php/extensions; ln -sfn $d $M/inst/lib/php/extensions/$(basename $d)   # usa las extensiones ya instaladas
if [ -n "$CLI" ]; then make -j12 sapi/cli/php PROF_FLAGS="-fprofile-use -fprofile-correction -Wno-missing-profile ${LTO:+-flto=12} $OPT2" > $M/$N-cli.log 2>&1 || { tail -5 $M/$N-cli.log | cut -c1-300; exit 1; }; cp sapi/cli/php $M/php-$N.n; mv -f $M/php-$N.n $M/php-$N; $M/php-$N -v | head -1; fi
