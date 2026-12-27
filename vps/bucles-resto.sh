#!/bin/bash
# bucles-resto.sh : tras bucles.sh. De donde sale lo que aun cuesta la biblioteca de --solo-bucles en paginas. C = cargada sin enlazar nada; N = todo se retira enseguida; M = la de verdad.
O=/trabajo/vps/resultados-resto-$(date +%Y%m%d-%H%M%S); mkdir -p "$O"; cd /trabajo/pruebas
NATIVO_CFLAGS="-DA_FAVOR=1000000000 -DEN_CONTRA=1" bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web-no.so --solo-bucles > "$O/web-no.txt" 2>&1; ls -la /obra/web-no.so
for l in web-b web-no; do LIB=/obra/$l.so HIJOS=1 bash /trabajo/docker/sirve.sh nativo > /dev/null 2>&1; sleep 2; for v in 5 60 300; do for k in $(seq $v); do for u in 8602/ 8602/user/login 8604/ 8604/?s=camino; do curl -s -o /dev/null "localhost:$u"; done; done; echo "$l, tras $v mas:"; python3 juicio.py /obra/$l.so; done; done
r() { f=$1; shift; echo "== $f"; python3 rota.py ${RONDAS:-30} 8 "$@" CALIENTA=20 GUARDA="$O/$f.json" > "$O/$f.txt" 2>&1; tail -9 "$O/$f.txt"; }
r cargada "VARIANTES=E C M" LIB=/obra/web-b.so LIB2=/obra/web-b.so
r retirada "VARIANTES=E L M" LIB=/obra/web-no.so LIB2=/obra/web-b.so
