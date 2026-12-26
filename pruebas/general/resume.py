#!/usr/bin/env python3
"""resume.py <carpeta> <casos...> : tabla de mide.sh. Cada repeticion es un proceso y aporta la mediana de sus vueltas; la razon de cada caso es la de las medianas,
la media es geometrica y el intervalo del 95 % sale de remuestrear las repeticiones (5000 veces, semilla fija)."""
import math, random, statistics as st, sys
D, casos = sys.argv[1], sys.argv[2:]; R = random.Random(1)
lee = lambda c, x: [float(l.split()[2]) for l in open(f'{D}/{c}.{x}') if l.startswith(c + ' ')]
d = {c: [lee(c, x) for x in 'poj'] for c in casos}; m = st.median
def raz(q):
    a = [(m(o) / m(p), m(o) / m(j)) for p, o, j in q]
    return a, [math.exp(sum(math.log(x[k]) for x in a) / len(a)) for k in (0, 1)]
a, g = raz(d.values()); b = [raz([[R.choices(x, k=len(x)) for x in t] for t in d.values()]) for _ in range(5000 if len(d['%s' % casos[0]][0]) > 2 else 1)]
ic = lambda v: '[%.3f-%.3f]' % (sorted(v)[int(len(v) * .025)], sorted(v)[int(len(v) * .975)])
print(f'{"caso":<12}{"PHP ms":>10}{"Opmelt ms":>11}{"JIT ms":>9}   Opmelt/PHP              Opmelt/JIT')
for i, c in enumerate(casos): print(f'{c:<12}{m(d[c][0]):>10.2f}{m(d[c][1]):>11.2f}{m(d[c][2]):>9.2f}   {a[i][0]:.3f} {ic([x[0][i][0] for x in b])}   {a[i][1]:.3f} {ic([x[0][i][1] for x in b])}')
print(f'media geometrica de {len(casos)}: Opmelt/PHP {g[0]:.3f} {ic([x[1][0] for x in b])}, Opmelt/JIT {g[1]:.3f} {ic([x[1][1] for x in b])}; {len(d[casos[0]][0])} repeticiones')
