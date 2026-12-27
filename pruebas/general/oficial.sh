#!/bin/bash
# oficial.sh [bench|micro_bench] : las baterias de los propios autores de PHP (Zend/bench.php y Zend/micro_bench.php, del codigo fuente que trae la imagen; no se copian aqui).
# R repeticiones alternadas de PHP, Opmelt (todo convertido, --registros) y el JIT de PHP. Tiempo de pared que da el propio programa, en ms. FIJO=nucleo.
B=${1:-bench}; D=/obra/oficial/$B; mkdir -p "$D"; cd "$D" || exit 1; [ -f $B.php ] || tar -xJf /usr/src/php.tar.xz --wildcards --strip-components=2 "*/Zend/$B.php"
sed -E 's/(number_format\(.*),3\)/\1,6)/; s/([(, ])24-/\160-/g' $B.php > p.php   # solo cambia los decimales con que escribe los tiempos y el hueco para ellos
X="bash /trabajo/docker/php-cli.sh"; J="php -d opcache.enable_cli=1 -d opcache.jit=tracing -d opcache.jit_buffer_size=128M -d opcache.interned_strings_buffer=32 -d memory_limit=1G"; [ -n "$FIJO" ] && T="taskset -c $FIJO"
: > volcado; chmod 600 volcado; env -u NATIVO_LIB NATIVO_GRABA="$D/volcado" $X p.php > /dev/null 2>&1; bash /trabajo/recomp/genera.sh "$D/volcado" "$D/n.so" ${OPC:---registros} > genera.log 2>&1 || { tail -5 genera.log; exit 1; }
: > a.txt; : > b.txt; : > c.txt; for r in $(seq ${R:-9}); do env -u NATIVO_LIB $T $X p.php >> a.txt; NATIVO_LIB="$D/n.so" $T $X p.php >> b.txt; $T $J p.php >> c.txt; done
python3 - <<'P' || exit 1
import re, sys
pat = re.compile(r'^(\S.*?) +(\d+\.\d{6})(?: +-?\d+\.\d{6})?$'); sin = {}; casos = []
for v, x in zip('abc', 'poj'):
    d = {}; sin[v] = []
    for l in open(v + '.txt'):
        m = pat.match(l.rstrip()); sin[v].append(m[1] if m else l)
        if m: d.setdefault(re.sub(r'\W+', lambda q: '_' if ' ' in q[0] else q[0].replace('/', ':'), m[1]).replace(' ', ''), []).append(float(m[2]) * 1e3)
    for k, t in d.items():
        open(f'{k}.{x}', 'w').write(''.join(f'{k} {y} {y}\n' for y in t))
    casos = [k for k in d if k != 'Total' and max(d[k]) > 0]
if sin['a'] != sin['b']: print('MAL: el resultado cambia'); sys.exit(1)
open('casos', 'w').write('\n'.join(casos))
P
mapfile -t C < casos; python3 /trabajo/pruebas/general/resume.py "$D" "${C[@]}"; python3 /trabajo/pruebas/general/resume.py "$D" Total | tail -1 | sed 's/^media geometrica de 1/programa entero/'
