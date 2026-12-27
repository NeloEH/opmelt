#!/bin/bash
# aritmetica.sh: (con OPC, las opciones del recompilador, basta con que haya alguna nativa) genera las funciones de aritmetica.php, las convierte a nativo y compara todos los casos con PHP.
D=/obra/detecta/aritmetica; rm -rf $D; mkdir -p $D; X="bash /trabajo/docker/php-cli.sh"; A=/trabajo/pruebas/aritmetica.php
php $A escribe $D/f.php; env -u NATIVO_LIB NATIVO_GRABA=$D/volcado $X $A $D/f.php > $D/php.txt || exit 1
bash /trabajo/recomp/genera.sh $D/volcado $D/n.so $OPC > $D/genera.log 2>&1 || { tail -20 $D/genera.log; exit 1; }
NATIVO_LIB=$D/n.so $X $A $D/f.php > $D/nativo.txt 2> $D/err || { cat $D/err; exit 1; }; cat $D/err
grep -qE " $([ -n "$OPC" ] && echo '[1-9][0-9]* de [0-9]+' || echo '([0-9]+) de \1') funciones nativas" $D/err || { echo 'MAL: no todas las funciones son nativas'; exit 1; }
cmp $D/php.txt $D/nativo.txt && echo "IGUAL: $(wc -l < $D/php.txt) casos" || { diff $D/php.txt $D/nativo.txt | head -20; echo "MAL: $(diff $D/php.txt $D/nativo.txt | grep -c '^<') casos distintos"; exit 1; }
