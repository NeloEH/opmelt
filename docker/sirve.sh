#!/bin/bash
# sirve.sh [graba|nativo] : (re)arranca base.sock y nativo.sock
cat > /obra/php-web.ini < /trabajo/docker/php-web.ini
for p in base nativo jit; do
 [ -f /run/$p.pid ] && kill $(cat /run/$p.pid) 2>/dev/null; sleep 0.5
 cat > /obra/fpm-$p.conf <<C
[global]
pid=/run/$p.pid
error_log=/obra/fpm-$p.log
[www]
user=www-data
group=www-data
listen=/run/$p.sock
listen.mode=0666
pm=static
pm.children=${HIJOS:-4}
pm.max_children=${HIJOS:-4}
clear_env=no
catch_workers_output=yes
C
 sed -i '/^pm.children/d' /obra/fpm-$p.conf
done
# FIJO=2 sujeta los tres servidores al mismo nucleo: este equipo los tiene rapidos y lentos y eso falsea la comparacion
F=${FIJO:+taskset -c $FIJO}
# FPM_BASE, FPM_JIT y FPM_NATIVO permiten usar otro motor de PHP en cada servidor; USUARIO=root solo para perfilar
sed -i "s/=www-data/=${USUARIO:-www-data}/" /obra/fpm-*.conf
DIRX="-d extension_dir=$(php-config --extension-dir)"
EX="$DIRX -d zend_extension=/obra/ext/modules/nativo.so"
env -u NATIVO_LIB $F ${FPM_BASE:-php-fpm} $DIRX -R -c /obra/php-web.ini -y /obra/fpm-base.conf $BASE_EXTRA -D
env -u NATIVO_LIB $F ${FPM_JIT:-php-fpm} $DIRX -R -c /obra/php-web.ini -y /obra/fpm-jit.conf ${JIT_OPC--d opcache.jit=tracing -d opcache.jit_buffer_size=256M} -D
if [ "$1" = graba ]; then touch /obra/web.vol; chmod 666 /obra/web.vol; NATIVO_GRABA=/obra/web.vol php-fpm -R -c /obra/php-web.ini -y /obra/fpm-nativo.conf $EX -D
else touch /obra/falta.txt; chmod 666 /obra/falta.txt; NATIVO_FALTA=/obra/falta.txt NATIVO_LIB=${LIB:-/obra/web.so} $F ${FPM_NATIVO:-php-fpm} -R -c /obra/php-web.ini -y /obra/fpm-nativo.conf $EX -D; fi
[ -f /run/nginx-n.pid ] && kill -0 $(cat /run/nginx-n.pid) 2>/dev/null && nginx -c /trabajo/docker/nginx.conf -s reload || nginx -c /trabajo/docker/nginx.conf
