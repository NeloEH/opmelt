#!/bin/bash
# bucles.sh : (ADEMAS= para no repetir las baterias con --registros; SIN_L=" " para no medir la biblioteca de la 0.3.0) en el contenedor «taller», tras prepara.sh. Mide recomp --solo-bucles (0.3.1): solo se convierten los bucles y cada uno se gana el paso a nativo.
# Criterios, escritos antes de medir:
#  1. mismo resultado que PHP en todo: casos dificiles y programas al azar con el juicio forzado a si, a no, a ratos y por defecto; las cuentas de aritmetica.php; las 25 paginas,
#     cuatro veces seguidas, con la biblioteca siempre nativa y con la de verdad. Uno distinto = no vale.
#  2. paginas (E = la extension sola, L = biblioteca de la 0.3.0, M = la nueva): «no estorba» si el limite alto de M/E es 1,01 o menos; «mejor que la 0.3.0» si el de M/L baja de 1,00.
#     Se repite con 60 peticiones de calentamiento por pagina en vez de 5 (P E M), para ver los juicios ya cerrados; la misma regla para M/E.
#  3. baterias con --solo-bucles: el limite alto de Opmelt/PHP por debajo de 0,50, para mantener «mas del doble de rapido».
#  4. memoria: el PSS del servidor con M no pasa del de L.
O=/trabajo/vps/resultados-bucles-$(date +%Y%m%d-%H%M%S); mkdir -p "$O"; exec > >(tee "$O/todo.txt") 2>&1; N=${FIJO:-7}; mal=0; G=/trabajo/pruebas/general; export A_LA_VEZ=${A_LA_VEZ:-6}
SI="-DA_FAVOR=-1000000"; NO="-DA_FAVOR=1000000000 -DEN_CONTRA=1"; RATOS="-DA_FAVOR=40 -DEN_CONTRA=100 -DPESO=10"
echo "== $(date) nucleo $N; carga $(cut -d' ' -f1-3 /proc/loadavg)"; grep -m1 "model name" /proc/cpuinfo; php -v | head -1; gcc --version | head -1
echo "== 1. igualdad"
i() { echo "-- $1"; NATIVO_CFLAGS="$2" OPC=--solo-bucles DESDE=$3 bash $G/prueba.sh $4 24 | tail -8; [ ${PIPESTATUS[0]} = 0 ] || mal=1; }
i "siempre nativo" "$SI" 20000 ${AZAR:-100}; i "se retira" "$NO" 21000 ${POCOS:-40}; i "a ratos" "$RATOS" 22000 ${POCOS:-60}; i "por defecto" "" 23000 ${POCOS:-40}
echo "-- cuentas, siempre nativo"; NATIVO_CFLAGS="$SI" OPC=--solo-bucles bash /trabajo/pruebas/aritmetica.sh || mal=1
echo "== 2. bibliotecas de las paginas"
g() { NATIVO_CFLAGS="$2" bash /trabajo/recomp/genera.sh /obra/web.vol /obra/$1.so $3 > "$O/$1.txt" 2>&1 || { tail -5 "$O/$1.txt"; mal=1; }; grep funciones "$O/$1.txt"; ls -la /obra/$1.so; }
[ -n "$SIN_L" ] || g web-solo "" --solo-registros; g web-si "$SI" --solo-bucles; g web-b "" --solo-bucles
for l in web-si web-b; do LIB=/obra/$l.so bash /trabajo/docker/sirve.sh nativo > /dev/null 2>&1; sleep 2; for k in 1 2 3 4; do echo "$l, vuelta $k:"; python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt > "$O/igual-$l-$k.txt" 2>&1 || mal=1; tail -2 "$O/igual-$l-$k.txt"; done; done
cd /trabajo/pruebas; r() { echo "== $1"; shift; f=$1; shift; python3 rota.py "$@" GUARDA="$O/$f.json" > "$O/$f.txt" 2>&1 || mal=1; tail -9 "$O/$f.txt"; }
r "3. paginas, calentando 5" paginas ${RONDAS:-42} 8 "VARIANTES=${SIN_L:+P }E ${SIN_L:-L }M" LIB=/obra/web-solo.so LIB2=/obra/web-b.so
r "4. paginas, calentando 60" paginas-caliente ${RONDAS:-42} 8 "VARIANTES=P E M" LIB2=/obra/web-b.so CALIENTA=60
echo "== 5. memoria"; python3 memoria-paginas.py "VARIANTES=${SIN_L:+P }E ${SIN_L:-L }M" LIB=/obra/web-solo.so LIB2=/obra/web-b.so > "$O/memoria.txt" 2>&1 || mal=1; tail -9 "$O/memoria.txt"
for o in --solo-bucles ${ADEMAS---registros}; do [ $o = --solo-bucles ] && { echo "== 6. tarde.php: PHP y nativo (ms)"; bash $G/tarde.sh || mal=1; }; [ $o = --solo-bucles ] && { bash $G/visitas.sh || mal=1; }; echo "== 6. bateria $o"; FIJO=$N R=${R:-15} V=${V:-9} OPC=$o bash $G/mide.sh || mal=1; mkdir -p "$O/general$o"; cp /obra/general/*.[poj] "$O/general$o/"
	for p in ajenos examen examen2; do echo "== 6. $p.php $o"; FIJO=$N R=${R:-15} V=${V:-9} P=$p.php SALIDA=/obra/$p OPC=$o bash $G/mide.sh || mal=1; mkdir -p "$O/$p$o"; cp /obra/$p/*.[poj] "$O/$p$o/"; done
	for b in bench micro_bench; do echo "== 6. Zend/$b.php $o"; FIJO=$N R=${R:-15} OPC=$o bash $G/oficial.sh $b || mal=1; mkdir -p "$O/$b$o"; cp /obra/oficial/$b/[abc].txt "$O/$b$o/"; done; done
echo "== fin $(date); mal=$mal"; sleep 1; exit $mal
