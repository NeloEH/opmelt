#!/bin/bash
# tarde.sh: tarde.php con PHP y con --solo-bucles. Falla si la biblioteca no se crea, si el resultado cambia o si lo nativo no baja a menos de la mitad.
v=/obra/bordes/tarde; f=$(dirname "$0")/tarde.php; php="bash /trabajo/docker/php-cli.sh"; mkdir -p /obra/bordes; rm -f $v.*; umask 077
: > $v.volcado; NATIVO_GRABA=$v.volcado $php $f > $v.p 2> $v.tp; bash /trabajo/recomp/genera.sh $v.volcado $v.so --solo-bucles > $v.log 2>&1 || { tail -5 $v.log; exit 1; }
NATIVO_LIB=$v.so $php $f > $v.o 2> $v.to; cat $v.tp $v.to; cmp $v.p $v.o || exit 1
awk 'NF != 2 || $2 != "ms" { print "salida inesperada: " $0; exit 1 } { t[NR] = $1 } END { if (NR != 2 || t[2] > t[1] / 2) { print "no gana"; exit 1 } printf "tarde.php: IGUAL y %.2f del tiempo de PHP\n", t[2] / t[1] }' $v.tp $v.to
