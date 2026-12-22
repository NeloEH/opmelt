#!/bin/bash
# FPM=<motor> LIB=<biblioteca> SALIDA=<nombre> simula.sh <base|nativo> <host:puerto> <uri> <peticiones> : instrucciones y fallos de cache por peticion (callgrind)
m=$1; host=$2; uri=$3; n=${4:-3}; export VALGRIND_LIB
sed "s#/run/base#/run/vg#g;s#/obra/fpm-base#/obra/fpm-vg#g" /obra/fpm-base.conf | grep -v '^pm' | sed 's/=www-data/=root/' > /obra/fpm-vg.conf; printf 'pm=static\npm.max_children=1\nrequest_terminate_timeout=0\n' >> /obra/fpm-vg.conf
rm -rf /tmp/cg; mkdir -m777 /tmp/cg; EX=; [ $m = nativo ] && { EX="-d zend_extension=/obra/ext/modules/opmelt.so"; export NATIVO_LIB=${LIB-/obra/web.so} NATIVO_PAGINAS=4k; }
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=49152,12,64 --LL=1310720,10,64 --callgrind-out-file=/tmp/cg/o.%p ${FPM:-php-fpm} -F -R -c /obra/php-web.ini -d extension_dir=$(php-config --extension-dir) -y /obra/fpm-vg.conf $EX >/tmp/vg.log 2>&1 &
for k in $(seq 60); do [ -S /run/vg.sock ] && break; sleep 1; done; sleep 3
raiz=/sitio/drupal/web; [ $host = localhost:8603 ] && raiz=/sitio/wp
pide(){ [ $host = localhost:8601 ] && mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; SCRIPT_FILENAME=$raiz/index.php SCRIPT_NAME=/index.php DOCUMENT_ROOT=$raiz DOCUMENT_URI=/index.php REQUEST_URI=$uri QUERY_STRING=${uri#*\?} REQUEST_METHOD=GET HTTP_HOST=$host SERVER_NAME=localhost SERVER_PORT=${host#*:} SERVER_PROTOCOL=HTTP/1.1 REMOTE_ADDR=127.0.0.1 cgi-fcgi -bind -connect /run/vg.sock > /tmp/cg/r; head -c 400 /tmp/cg/r | grep -aqE "^(Status: 5|PHP message)" && echo "ERROR EN LA PAGINA $(head -c 300 /tmp/cg/r)" >&2; wc -c < /tmp/cg/r; }
for k in 1 2 3; do pide >/dev/null; done; echo "$SALIDA $uri $(wc -c < /tmp/cg/r) bytes" >> /tmp/simula.log
h=$(cat /proc/$(cat /run/vg.pid)/task/$(cat /run/vg.pid)/children | tr -d ' ')
for k in $(seq $n); do pide > /dev/null; done
kill -QUIT $(cat /run/vg.pid); wait; cp $(ls -S /tmp/cg/o.$h* | head -1) /obra/cg-${SALIDA:-$m}-$n; rm -f /run/vg.sock
