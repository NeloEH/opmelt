#!/bin/bash
# mide.sh [casos] : (P=ajenos.php o examen.php para otros programas) cada programa de numeros.php con PHP, con el codigo nativo de Opmelt y con el JIT de PHP. El detector no interviene: se convierten todas las funciones
# del archivo (--registros) y se compara el resultado. V vueltas dentro de cada proceso, R repeticiones alternadas; resume.py hace la tabla (CPU, ms).
cd /trabajo/pruebas/general || exit 1; P=${P:-numeros.php}; D=${SALIDA:-/obra/general}; V=${V:-7}; R=${R:-3}; X="bash /trabajo/docker/php-cli.sh"; J="php -d opcache.enable_cli=1 -d opcache.jit=tracing -d opcache.jit_buffer_size=128M -d opcache.interned_strings_buffer=32 -d memory_limit=1G"
C=${*:-$(php $P)}; [ -n "$FIJO" ] && T="taskset -c $FIJO"; mkdir -p $D
if [ -z "$SIN_GENERA" ]; then : > $D/volcado; chmod 600 $D/volcado; env -u NATIVO_LIB NATIVO_GRABA=$D/volcado $X $P $(php $P | cut -d" " -f1) 1 > /dev/null 2>&1; bash /trabajo/recomp/genera.sh $D/volcado $D/n.so ${OPC:---registros} > $D/genera.log 2>&1 || { grep -m12 -E "error|FALLA|panick" $D/genera.log; exit 1; }; fi
for c in $C; do : > $D/$c.p; : > $D/$c.o; : > $D/$c.j; done
for r in $(seq $R); do for c in $C; do
	env -u NATIVO_LIB $T $X $P $c $V > $D/$c.a 2>> $D/$c.p; NATIVO_LIB=$D/n.so $T $X $P $c $V > $D/$c.b 2>> $D/$c.o || echo "FALLA $c"; $T $J $P $c $V > $D/$c.c 2>> $D/$c.j
	cmp -s $D/$c.a $D/$c.b || { echo "MAL $c: el resultado cambia"; M=1; }; cmp -s $D/$c.a $D/$c.c || echo "ojo $c: el JIT de PHP da otro resultado"; done; done
python3 resume.py $D $C; [ -z "$M" ]
