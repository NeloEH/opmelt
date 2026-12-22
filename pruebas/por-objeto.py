#!/usr/bin/env python3
# por-objeto.py <a> <b>: instrucciones por peticion de cada objeto (php-fpm, cada .so, libc...) en dos perfiles de simula-varios.py (/obra/cg-<nombre>-{1,5}),
# y la diferencia b - a. Sirve cuando el ejecutable no tiene simbolos o las bibliotecas cambian de direccion entre variantes.
import collections, re, sys
def lee(p):
    ob = {}; cur = None; r = collections.Counter(); salta = False; ev = None
    for l in open(p, errors='replace'):
        if l.startswith('events:'): ev = l.split()[1:]; continue
        m = re.match(r'(c?ob)=\((\d+)\)(?: (.*))?', l)
        if m:
            if m[3]: ob[m[2]] = m[3].strip()
            if m[1] == 'ob': cur = ob[m[2]]
            continue
        if l.startswith('calls='): salta = True; continue
        if l[:1].isdigit() or l[:1] in '+-*':
            if salta: salta = False; continue
            x = l.split()
            if len(x) > 1 and cur: r[cur] += int(x[1])
    return r
a, b = sys.argv[1], sys.argv[2]
por = {}
for n in (a, b): x1, x5 = lee(f'/obra/cg-{n}-1'), lee(f'/obra/cg-{n}-5'); por[n] = {k: (x5[k] - x1[k]) / 4 for k in set(x1) | set(x5)}
ks = sorted(set(por[a]) | set(por[b]), key=lambda k: -abs(por[b].get(k, 0) - por[a].get(k, 0)))
print(f"{'objeto':60}{a:>14}{b:>14}{'b - a':>14}")
print(f"{'TOTAL':60}{sum(por[a].values()):14,.0f}{sum(por[b].values()):14,.0f}{sum(por[b].values()) - sum(por[a].values()):14,.0f}")
for k in ks[:15]: print(f"{k[-60:]:60}{por[a].get(k, 0):14,.0f}{por[b].get(k, 0):14,.0f}{por[b].get(k, 0) - por[a].get(k, 0):14,.0f}")
