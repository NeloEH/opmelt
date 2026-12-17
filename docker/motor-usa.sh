#!/bin/bash
# motor-usa.sh [biblioteca] : recorre los sitios con el motor que mide y lo recompila con ese perfil. Deja fpm-pgo (sin nativo en el perfil) o fpm-pgon (con nativo).
L=$1; S=fpm-pgo; M=$((8601)); [ -n "$L" ] && { S=fpm-pgon; M=8602; }
cd /obra/motor/src; find . -name '*.gcda' -delete
if [ -n "$L" ]; then USUARIO=root HIJOS=1 FPM_NATIVO=/obra/motor/fpm-mide LIB=$L bash /trabajo/docker/sirve.sh nativo; P=nativo; else USUARIO=root HIJOS=1 FPM_BASE=/obra/motor/fpm-mide bash /trabajo/docker/sirve.sh nativo; P=base; fi
sleep 2; curl -s -o /dev/null -w 'portada %{http_code}\n' localhost:$M/
for k in 1 2 3 4; do mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; while read p r; do curl -s -o /dev/null "localhost:$((p+M-8601))$r"; done < /trabajo/pruebas/rutas.txt; done
h=$(cat /run/$P.pid); t=$(cat /proc/$h/task/$h/children | tr -d ' ')
# El hijo termina sin escribir sus contadores: se los pedimos con gdb antes de parar nada.
find . -name '*.gcda' -delete; gdb -p $t -batch -ex 'call (void)__gcov_dump()' >/tmp/gdb.txt 2>&1; tail -2 /tmp/gdb.txt
find . -name '*.gcda' | tar cf /tmp/gcda.tar -T -; kill -9 $h $t; sleep 1; tar xf /tmp/gcda.tar
gcov-dump $(find Zend -name zend_hash.gcda | head -1) | grep SUMMARY; echo "perfiles: $(find . -name '*.gcda' | wc -l)"
make prof-clean >/dev/null 2>&1; echo "tras limpiar: $(find . -name '*.gcda' | wc -l)"
make -j12 sapi/fpm/php-fpm PROF_FLAGS="-fprofile-use -fprofile-correction -Wno-missing-profile" > /obra/motor/make2.log 2>&1
cp sapi/fpm/php-fpm /obra/motor/$S; ls -la /obra/motor/$S; tail -1 /obra/motor/make2.log | cut -c1-200
