#!/usr/bin/env python3
# por-funcion.py <a> <b>: Ir e I1mr exclusivos por (objeto, archivo, funcion), por peticion ((n5-n1)/4), en dos perfiles de simula-varios.py, y por grupos
# (codigo generado, execute_ex, manejadores sueltos de Zend, resto de Zend, libc). Las sumas por grupo deben cuadrar con el total (salvo lo bajo el umbral).
import subprocess, re, sys, collections
def lee(n):
    r = {}
    for k in (1, 5):
        t = subprocess.run(['callgrind_annotate', '--inclusive=no', '--threshold=100', '--show=Ir,I1mr,ILmr', '--auto=no', f'/obra/cg-{n}-{k}'], capture_output=True, text=True).stdout
        for l in t.splitlines():
            m = re.match(r'\s*([\d,]+)\s+\(\s*[\d.]+%\)\s+([\d,]+)\s+\(\s*[\d.]+%\)\s+([\d,]+)\s+\(\s*[\d.]+%\)\s+(.*)', l)
            if m:
                v = [int(x.replace(',', '')) for x in m.groups()[:3]]; f = m[4].split(' [')[0]; o = m[4].split(' [')[-1].rstrip(']') if ' [' in m[4] else ('generado' if '/obra/p-' in m[4] else '')
                d = r.setdefault((o, f), [0, 0, 0, 0, 0, 0]); i = 0 if k == 1 else 3
                for j in range(3): d[i + j] += v[j]
    return {x: [(v[3 + j] - v[j]) / 4 for j in range(3)] for x, v in r.items()}
es_gen = lambda o: o == 'generado' or (o.startswith('/obra/') and o.endswith('.so') and 'fpm' not in o and '/ext/' not in o)   # la biblioteca de Opmelt
a, b = lee(sys.argv[1]), lee(sys.argv[2]); ob = collections.Counter()
for (o, f), v in b.items():
    if es_gen(o): ob['rt' if 'rt.' in f.split(':')[0] else f.split(':')[0]] += v[0]
print('codigo generado por archivo:', {k: f'{v:,.0f}' for k, v in ob.most_common(8)})
k = set(a) | set(b); d = sorted(k, key=lambda x: -abs(b.get(x, [0]*3)[1] - a.get(x, [0]*3)[1]))
print(f"{'funcion':70}{'Ir a':>12}{'Ir b':>12}{'I1mr a':>10}{'I1mr b':>10}")
for x in d[:25]:
    va, vb = a.get(x, [0]*3), b.get(x, [0]*3); print(f"{(x[1][-55:] + ' ' + x[0].split('/')[-1])[:70]:70}{va[0]:12,.0f}{vb[0]:12,.0f}{va[1]:10,.0f}{vb[1]:10,.0f}")
def grupo(o, f):
    if es_gen(o): return 'codigo generado (con rt.c incrustado)'
    if 'fpm' in o: return 'execute_ex' if 'execute_ex' in f else 'manejadores sueltos de Zend' if ('_HANDLER' in f or '_helper' in f) else 'resto de Zend'
    return 'libc y otros' if o else 'sin objeto'
for nom, d in (('E', a), ('L', b)):
    g = collections.Counter(); h = collections.Counter()
    for (o, f), v in d.items():
        if f == 'PROGRAM TOTALS' or 'events annotated' in f: continue
        g[grupo(o, f)] += v[0]; h[grupo(o, f)] += v[1]
    print(nom, 'suma', f'{sum(g.values()):,.0f}', {k: f'{g[k]:,.0f} Ir / {h[k]:,.0f} I1mr' for k in sorted(g)})
