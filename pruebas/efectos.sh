cd /trabajo/pruebas
for f in efectos revision; do
 rm -f /obra/ef.vol; NATIVO_GRABA=/obra/ef.vol n $f.php > /obra/ef.a 2>&1; php $f.php > /obra/ef.0 2>&1
 bash /trabajo/recomp/genera.sh /obra/ef.vol /obra/ef.so 2>&1 | grep -E "funciones|rror"
 NATIVO_LIB=/obra/ef.so n $f.php > /obra/ef.b 2>&1; echo "salida $?"; diff /obra/ef.0 /obra/ef.b && echo "$f: IGUAL ($(wc -l < /obra/ef.b) lineas)"
done
