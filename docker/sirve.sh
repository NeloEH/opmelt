#!/bin/bash
# sirve.sh [graba|nativo] : (re)arranca base.sock y nativo.sock
# MOTOR=<nombre> sirve.sh nativo : 8602/8604 con el motor ajustado de motor.sh y paginas grandes; sin biblioteca nativa, salvo que se indique en LIB
if [ -n "$MOTOR" ]; then export FPM_NATIVO=/obra/motor/fpm-$MOTOR LIB=${LIB-}; fi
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
 # PICO=1 (pruebas/memoria-paginas.py; nunca al medir CPU): al terminar cada peticion se apunta memory_get_peak_usage() en /obra/picos/<pid>.log, desde una
 # funcion de cierre que se registra durante el cierre (corre despues de las que la aplicacion registro antes del cierre; no ve las que se registren despues de ella ni los destructores)
 [ -n "$PICO" ] && echo 'php_admin_value[auto_prepend_file]=/obra/pico.php' >> /obra/fpm-$p.conf
done
[ -n "$PICO" ] && { mkdir -p /obra/picos; chown ${USUARIO:-www-data} /obra/picos; echo '<?php register_shutdown_function(function () { register_shutdown_function(function () { file_put_contents("/obra/picos/" . getmypid() . ".log", memory_get_peak_usage() . "\n", FILE_APPEND); }); });' > /obra/pico.php; }
# FIJO=2 sujeta los tres servidores al mismo nucleo: este equipo los tiene rapidos y lentos y eso falsea la comparacion
F=${FIJO:+taskset -c $FIJO}
# NATIVO_OPC sustituye las opciones del servidor nativo (sin la extension, para rotar variantes entre servidores).
# FPM_BASE, FPM_JIT y FPM_NATIVO permiten usar otro motor de PHP en cada servidor; ENV_* y BASE_EXTRA, JIT_OPC y NATIVO_EXTRA, otras variables y opciones; LIB vacio, sin biblioteca nativa; USUARIO=root solo para perfilar
sed -i "s/=www-data/=${USUARIO:-www-data}/" /obra/fpm-*.conf
DIRX="-d extension_dir=$(php-config --extension-dir)"
EX="$DIRX -d zend_extension=/obra/ext/modules/opmelt.so"
# MIDE_ARRANQUE=1: el CPU del proceso que arranca cada servidor (inicia los modulos y se va al pasar a segundo plano) queda en /run/arranque-<servidor>.ms
M() { [ -n "$MIDE_ARRANQUE" ] && echo "python3 /trabajo/pruebas/cpu-proceso.py /run/arranque-$1.ms"; }
# Si un servidor no arranca, el script termina con error (antes lo tapaba el exito de nginx)
$(M base) env -u NATIVO_LIB $ENV_BASE $F ${FPM_BASE:-php-fpm} $DIRX -R -c /obra/php-web.ini -y /obra/fpm-base.conf $BASE_EXTRA -D || { echo "sirve.sh: no arranca base" >&2; exit 1; }
$(M jit) env -u NATIVO_LIB $ENV_JIT $F ${FPM_JIT:-php-fpm} $DIRX -R -c /obra/php-web.ini -y /obra/fpm-jit.conf ${JIT_OPC--d opcache.jit=tracing -d opcache.jit_buffer_size=256M} -D || { echo "sirve.sh: no arranca jit" >&2; exit 1; }
if [ "$1" = graba ]; then touch /obra/web.vol; chmod 600 /obra/web.vol; NATIVO_GRABA=/obra/web.vol php-fpm -R -c /obra/php-web.ini -y /obra/fpm-nativo.conf $EX -D || { echo "sirve.sh: no arranca nativo" >&2; exit 1; }
else touch /obra/falta.txt; chmod 600 /obra/falta.txt; NATIVO_FALTA=/obra/falta.txt NATIVO_LIB=${LIB-/obra/web.so} $(M nativo) env $ENV_NATIVO $F ${FPM_NATIVO:-php-fpm} -R -c /obra/php-web.ini -y /obra/fpm-nativo.conf $DIRX ${NATIVO_OPC-$EX} $NATIVO_EXTRA -D || { echo "sirve.sh: no arranca nativo" >&2; exit 1; }; fi
[ -f /run/nginx-n.pid ] && kill -0 $(cat /run/nginx-n.pid) 2>/dev/null && nginx -c /trabajo/docker/nginx.conf -s reload || nginx -c /trabajo/docker/nginx.conf
