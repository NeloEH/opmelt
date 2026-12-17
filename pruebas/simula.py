#!/usr/bin/env python3
# Instrucciones y fallos de cache de UNA peticion: diferencia entre muchas y pocas. simula.py host uri [lib]
import subprocess, sys, re, os
def tot(m, n):
    subprocess.run(['bash', '/trabajo/pruebas/simula.sh', m, sys.argv[1], sys.argv[2], str(n)], check=True, env={**os.environ, **({'LIB': sys.argv[3]} if len(sys.argv) > 3 else {})})
    t = open(f'/obra/cg-{m}-{n}').read(); ev = re.search(r'^events: (.*)', t, re.M)[1].split(); v = re.findall(r'^(?:totals|summary): (.*)', t, re.M)[-1].split()
    return dict(zip(ev, map(int, v + ['0'] * 9)))
r = {}
for m in ['base', 'nativo']:
    a, b = tot(m, 1), tot(m, 9); r[m] = {k: (b[k] - a[k]) / 8 for k in b}
for k in next(iter(r.values())): print(f'{k:6}' + ''.join(f'{r[m][k]:14,.0f}' for m in r) + (f"{r['nativo'][k] / max(1, r['base'][k]):8.2f}" if len(r) > 1 else ''))
