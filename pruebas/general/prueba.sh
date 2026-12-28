#!/bin/bash
# prueba.sh [semillas] [funciones] : lo nativo tiene que dar lo mismo que PHP en los casos dificiles (bordes.php), en las cuentas de la bateria y en programas al azar.
cd /trabajo/pruebas/general || exit 1; X="timeout 60 bash /trabajo/docker/php-cli.sh"; mal=0; mkdir -p /obra/bordes
uno() { # nombre programa
	local D=/obra/bordes n=${1:?} v; v=/obra/bordes/$n.volcado; : > $v; chmod 600 $v; env -u NATIVO_LIB $X "$2" > $D/$n.php.txt 2>&1; local p=$?; env -u NATIVO_LIB NATIVO_GRABA=$v $X "$2" > /dev/null 2>&1
	bash /trabajo/recomp/genera.sh $v $D/$n.so ${OPC:---registros} > $D/$n.log 2>&1 || { echo "FALLA al generar $n"; grep -m5 -E "error|panick" $D/$n.log; return 1; }
	NATIVO_LIB=$D/$n.so $X "$2" > $D/$n.nat.txt 2>&1; local s=$?
	if [ $s = $p ] && cmp -s $D/$n.php.txt $D/$n.nat.txt; then return 0; fi; echo "MAL $n (salida $s; PHP, $p)"; diff -a $D/$n.php.txt $D/$n.nat.txt | cut -c1-330 | head -${LINEAS:-6}; return 1; }
uno bordes bordes.php && echo "bordes: IGUAL ($(wc -l < /obra/bordes/bordes.php.txt) lineas)" || mal=1
for c in cierre metodos revision valores; do uno $c $c.php && echo "$c: IGUAL ($(wc -l < /obra/bordes/$c.php.txt) lineas)" || mal=1; done
export YA_COMPILADO=1 OPC; una() { python3 fuzz.py $1 $2 > /obra/bordes/azar$1.php || { echo "azar$1" >> /obra/bordes/malas; return 1; }; uno azar$1 /obra/bordes/azar$1.php || echo "azar$1" >> /obra/bordes/malas; python3 clases.py $1 > /obra/bordes/clases$1.php && uno clases$1 /obra/bordes/clases$1.php || echo "clases$1" >> /obra/bordes/malas; python3 filas.py $1 > /obra/bordes/filas$1.php && uno filas$1 /obra/bordes/filas$1.php || echo "filas$1" >> /obra/bordes/malas; }; export -f una uno; export X LINEAS; : > /obra/bordes/malas
seq ${DESDE:-1} $((${DESDE:-1} + ${1:-20} - 1)) | xargs -P${A_LA_VEZ:-4} -I{} bash -c "una {} ${2:-40}"; mal=$((mal + $(wc -l < /obra/bordes/malas)))
[ $mal = 0 ] && echo "TODO IGUAL: bordes y ${1:-20} programas al azar de ${2:-40} funciones, y otros tantos con clases y con filas y objetos" || { echo "$mal con diferencias"; exit 1; }
