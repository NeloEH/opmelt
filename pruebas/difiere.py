#!/usr/bin/env python3
# difiere.py <a> <b> [n] : en que funciones de C ejecuta mas instrucciones por peticion la variante b que la a (perfiles de simula-varios.py en /obra/cg-*).
import collections, re, sys
def lee(p):
    nom = {}; cur = None; r = collections.Counter(); ll = collections.Counter(); sal = False
    for l in open(p, errors='replace'):
        if l.startswith('fn=') or l.startswith('cfn='):
            m = re.match(r'c?fn=\((\d+)\)(?: (.*))?', l); nom.setdefault(m[1], m[2])
            if l[0] == 'f': cur = nom[m[1]]
        elif l.startswith('calls='): sal = True
        elif l[0] in '0123456789+-*':
            if sal: sal = False; continue
            q = l.split(); r[cur] += int(q[1]); ll[cur] += int(q[4]) if len(q) > 4 else 0
    return r, ll
def uno(n): (a, x), (b, y) = lee(f'/obra/cg-{n}-5'), lee(f'/obra/cg-{n}-1'); return {re.sub(r"'\d+$|\.(cold|part|isra|constprop).*", '', k): 0 for k in a} and agr(a, b), agr(x, y)
def agr(a, b):
    c = collections.Counter()
    for k in a: c['(funciones nativas F...)' if re.match(r'F[0-9a-f]{16}', k or '') else '(puertas P...)' if re.match(r'P[0-9a-f]{16}', k or '') else re.sub(r"'\d+$|\.(cold|part|isra|constprop).*", '', k or '?')] += (a[k] - b[k]) / 4
    return c
(a, x), (b, y) = uno(sys.argv[1]), uno(sys.argv[2]); n = int(sys.argv[3]) if len(sys.argv) > 3 else 25
print(f'total {sum(a.values()):,.0f} -> {sum(b.values()):,.0f}'); d = {k: b[k] - a[k] for k in set(a) | set(b)}
for k in sorted(d, key=lambda k: -abs(d[k]))[:n]: print(f'{d[k]:+13,.0f}   {a[k]:12,.0f} -> {b[k]:12,.0f}   fallos de codigo {y[k] - x[k]:+9,.0f}   {k[:60]}')
