#!/bin/bash
# nativo.sh : en el contenedor «taller», tras prepara.sh. Mide el codigo nativo de Opmelt (version en registros) con PHP corriente: igualdad, velocidad frente a PHP y a su JIT,
# y lo que cuesta tener el detector encendido en paginas reales. Criterios, escritos antes de medir:
#  1. mismo resultado que PHP en todo: bordes.php, 60 programas al azar, 136525 cuentas, la bateria y las 25 paginas con todo en registros. Uno distinto = no vale.
#  2. baterias (la propia y las dos de los autores de PHP): el limite alto de Opmelt/PHP por debajo de 0,50 para decir «el doble de rapido»; por debajo de 1,00 en Opmelt/JIT para decir que gana a su JIT.
#  3. detector: el limite alto de D/E en paginas, 1,03 o menos. SIN_DETECTOR=1 si no ha cambiado la extension.
#  4. paginas reales con una biblioteca que solo tiene lo que va en registros: se dira que ayuda si el limite alto de L/E baja de 1,00, y que estorba si el bajo pasa de 1,00.
O=/trabajo/vps/resultados-nativo-$(date +%Y%m%d-%H%M%S); mkdir -p "$O"; exec > >(tee "$O/todo.txt") 2>&1; N=${FIJO:-7}; mal=0
echo "== $(date) nucleo $N; carga $(cut -d' ' -f1-3 /proc/loadavg)"; grep -m1 "model name" /proc/cpuinfo; php -v | head -1; gcc --version | head -1
echo "== 1. igualdad"; DESDE=5000 A_LA_VEZ=6 bash /trabajo/pruebas/general/prueba.sh ${AZAR:-60} 24 || mal=1; bash /trabajo/pruebas/aritmetica.sh || mal=1; bash /trabajo/pruebas/detecta-nativo.sh | tail -3 || mal=1
echo "== 2. bateria"; FIJO=$N R=${R:-15} V=${V:-9} bash /trabajo/pruebas/general/mide.sh || mal=1; cp /obra/general/*.p /obra/general/*.o /obra/general/*.j "$O/"
for b in bench micro_bench; do echo "== 2. Zend/$b.php"; FIJO=$N R=${R:-15} bash /trabajo/pruebas/general/oficial.sh $b || mal=1; mkdir -p "$O/$b"; cp /obra/oficial/$b/[abc].txt "$O/$b/"; done
echo "== 3. paginas con todo en registros"; bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web-reg.so --registros --todas > "$O/web-reg.txt" 2>&1 || { tail -5 "$O/web-reg.txt"; mal=1; }; ls -la /obra/web.so /obra/web-reg.so
LIB=/obra/web-reg.so bash /trabajo/docker/sirve.sh nativo > /dev/null 2>&1; sleep 2; python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt > "$O/paginas.txt" 2>&1 || mal=1; tail -2 "$O/paginas.txt"
[ -n "$SIN_DETECTOR" ] || { echo "== 4. detector"; rm -f /obra/detecta/rota.tsv; cd /trabajo/pruebas && python3 rota.py ${RONDAS:-40} 8 "VARIANTES=P E D" > "$O/detector.txt" 2>&1; tail -14 "$O/detector.txt"; python3 memoria-paginas.py "VARIANTES=P E D" > "$O/memoria.txt" 2>&1; tail -12 "$O/memoria.txt"; }
echo "== 5. paginas con solo lo que va en registros"; bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web-solo.so --solo-registros > "$O/web-solo.txt" 2>&1 || { tail -5 "$O/web-solo.txt"; mal=1; }; grep funciones "$O/web-solo.txt"; ls -la /obra/web-solo.so
LIB=/obra/web-solo.so bash /trabajo/docker/sirve.sh nativo > /dev/null 2>&1; sleep 2; python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt > "$O/paginas-solo.txt" 2>&1 || mal=1; tail -2 "$O/paginas-solo.txt"
cd /trabajo/pruebas && python3 rota.py ${RONDAS:-40} 8 "VARIANTES=P E L" LIB=/obra/web-solo.so > "$O/solo.txt" 2>&1 || mal=1; tail -14 "$O/solo.txt"
echo "== fin $(date); mal=$mal"; sleep 1; exit $mal
