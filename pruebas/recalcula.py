# recalcula.py <rota.json> <a> <b>: el cociente a/b de rota.py (mismo metodo) con los extremos sin redondear, desde los crudos
import json, math, random, statistics as st, sys
d = json.load(open(sys.argv[1])); a, b = sys.argv[2], sys.argv[3]; P = ('base', 'control', 'nativo'); random.seed(1)
rots = sorted({tuple(r['rotacion']) for r in d['reinicios']}); pares = []
for r in d['reinicios']:
    v = dict(zip(P, r['rotacion'])); inv = {x: p for p, x in v.items()}; T = r['casos']
    pares.append((rots.index(tuple(r['rotacion'])), {n: math.log(st.median(x / y for x, y in zip(T[n][inv[a]], T[n][inv[b]]))) for n in T}))
def m(sel): g = {}; [g.setdefault(r, []).append(sum(x.values()) / len(x)) for r, x in sel]; return math.exp(sum(st.mean(x) for x in g.values()) / len(g))
por = {}; [por.setdefault(r, []).append((r, x)) for r, x in pares]
bs = sorted(m([x for r in por for x in random.choices(por[r], k=len(por[r]))]) for _ in range(4000))
print(f'{a}/{b} {m(pares):.5f} [{bs[100]:.5f}-{bs[3899]:.5f}]')
