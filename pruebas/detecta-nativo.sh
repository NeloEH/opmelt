#!/bin/bash
# detecta-nativo.sh [programa.php]: el camino completo con cualquier programa PHP: el detector senala los bucles que gastan CPU, el recompilador convierte solo
# esas funciones, y se compara el resultado (tiene que ser identico) y el tiempo, alternando PHP y nativo. Orientativo: linea de comandos y un equipo.
P=${1:-/trabajo/pruebas/calculo.php}; D=/obra/detecta/nativo; N=${N:-9}; rm -rf $D; mkdir -p $D; X="bash /trabajo/docker/php-cli.sh"
env -u NATIVO_LIB NATIVO_GRABA=$D/volcado $X -d opmelt.detecta=$D/d.tsv $P > $D/0 2> /dev/null || exit 1
php /trabajo/detector/informe.php $D/d.tsv --es | sed -n '/^Bucles/,/^$/p'
php /trabajo/detector/informe.php $D/d.tsv --candidatas > $D/lista || exit 1; [ -s $D/lista ] || { echo "sin candidatas"; exit 0; }
bash /trabajo/recomp/genera.sh $D/volcado $D/nativo.so --solo $D/lista > $D/genera.log 2>&1 || { tail -20 $D/genera.log; exit 1; }; grep funciones $D/genera.log
cat > $D/enlaza.php <<'E'
<?php register_shutdown_function(function () { fprintf(STDERR, "enlazadas=%d\n", opmelt_info()['enlazadas']); }); require $argv[1];
E
NATIVO_LIB=$D/nativo.so $X $D/enlaza.php $P 2>&1 > /dev/null | grep -q "^enlazadas=$(grep -c . $D/lista)$" || { echo "MAL: no se enlazaron todas las candidatas"; exit 1; }
for i in $(seq $N); do env -u NATIVO_LIB $X $P > $D/a 2>> $D/php.ms || exit 1; NATIVO_LIB=$D/nativo.so $X $P > $D/b 2>> $D/nativo.ms || exit 1; cmp $D/0 $D/a && cmp $D/a $D/b || { echo "MAL: el resultado cambia"; exit 1; }; done
echo "resultado identico en $N vueltas"; for f in php nativo; do echo "$f: mediana $(sort -n $D/$f.ms | sed -n "$(((N + 1) / 2))p")"; done
