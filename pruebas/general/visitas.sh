#!/bin/bash
# visitas.sh: el juicio de --solo-bucles en un servidor web. Tras 40 visitas a visitas.php, el bucle largo tiene que estar en nativo y el corto, retirado; y la pagina, igual que con PHP.
D=/obra/bordes/visitas; F=/trabajo/pruebas/general; php="bash /trabajo/docker/php-cli.sh"; mkdir -p /obra/bordes; rm -f $D.*; umask 077; : > $D.volcado
NATIVO_GRABA=$D.volcado $php $F/visitas.php > $D.p; bash /trabajo/recomp/genera.sh $D.volcado $D.so --solo-bucles > $D.log 2>&1 || { tail -5 $D.log; exit 1; }
NATIVO_LIB=$D.so $php -S 127.0.0.1:8699 -t $F > $D.srv 2>&1 & sleep 1; pid=$(pgrep -f "127.0.0.1:8699" | tail -1); mal=0
for i in $(seq 40); do curl -s 127.0.0.1:8699/visitas.php | cmp -s - $D.p || mal=1; done
r=$(python3 /trabajo/pruebas/juicio.py $D.so $pid); kill $pid; echo "$r"; [ $mal = 0 ] || { echo "MAL: la pagina cambia"; exit 1; }
[[ "$r" == *"'en nativo': 1"* && "$r" == *"'retirado': 1"* ]] && echo "visitas.php: IGUAL, y cada bucle como debe" || { echo "MAL: se esperaba uno en nativo y otro retirado"; tail -3 $D.srv; exit 1; }
