#!/usr/bin/env python3
# compara-m.py <carpeta> [memoria|arranque]: M (vps68-o3) frente a L (vps68) con las 4 parejas alternadas de «mide.sh m» (2 reinicios por tanda: 8 por lado).
# Decide una sola medida, fijada antes de medir: memoria = PSS total del servidor nativo; arranque = CPU total del recorrido en frio del servidor nativo.
# El resto (USS, primeras peticiones) se muestra aparte. Criterio: «M menor» si el maximo de M queda por debajo del minimo de L, «M mayor» al reves;
# si no, «sin separacion de rangos» (descriptivo: no es una prueba ni un intervalo del 95 %).
# Control de deriva: base y control no cargan biblioteca; la campana no vale si su mediana M/L se sale de 0,98-1,02 o difiere mas de 2 MB (memoria),
# o se sale de 0,95-1,05 (arranque). Tambien se comprueba que en cada reinicio estaba cargada la biblioteca pedida, con 68 funciones y alguna enlazada.
import json, os, statistics as st, sys
O, Q = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else 'memoria')
BIB = {'L': 'vps68', 'M': 'vps68-o3'}; DECIDE = {'memoria': 'PSS', 'arranque': 'cpu'}[Q]; TANDAS, REINICIOS = 4, 2
def carga(b):
    out = []
    for k in range(1, TANDAS + 1):
        f = os.path.join(O, f'{Q}-{b}-{k}.json')
        if not os.path.exists(f): sys.exit(f'falta {f}')
        d = json.load(open(f)); lib = f'/obra/{b}.so'
        pedida = d['entorno']['LIB'] if Q == 'memoria' else d['lib']
        if pedida != lib: sys.exit(f'{f}: se pidio {pedida}, no {lib}')
        if len(d['info']) != REINICIOS: sys.exit(f'{f}: {len(d["info"])} reinicios, se esperaban {REINICIOS}')
        for i in d['info']:
            if (i.get('biblioteca'), i.get('funciones_en_biblioteca')) != (lib, 68) or not i.get('enlazadas'): sys.exit(f'{f}: biblioteca cargada {i.get("biblioteca")}, {i.get("funciones_en_biblioteca")} funciones, {i.get("enlazadas")} enlazadas')
        out.append(d)
    return out
def valores(ds, n):
    out = []
    for d in ds:
        if Q == 'memoria':
            for r in d['crudos'][n]:
                s = r['smaps_rollup']; out.append({'PSS': sum(x.get('Pss', 0) for x in s), 'USS': sum(x.get('Private_Clean', 0) + x.get('Private_Dirty', 0) for x in s)})
        else:
            v = d['res'][n]; out += [{k: v[k][i] for k in v if k != 'arranque'} for i in range(len(v['cpu']))]
    if len(out) != TANDAS * REINICIOS: sys.exit(f'{n}: {len(out)} observaciones, se esperaban {TANDAS * REINICIOS}')
    return out
D = {v: carga(b) for v, b in BIB.items()}
print(f'{Q}: {TANDAS} parejas alternadas (L-M, M-L, L-M, M-L), {REINICIOS} reinicios por tanda; decide {DECIDE} del servidor nativo')
print(f'{"servidor, medida":28}{"L mediana [min-max]":>26}{"M mediana [min-max]":>26}{"M/L":>8}  ')
valida = True; veredicto = ''
for n in ('nativo', 'base', 'control'):
    L, M = valores(D['L'], n), valores(D['M'], n)
    for k in L[0]:
        a, b = [x[k] for x in L], [x[k] for x in M]; q = st.median(b) / st.median(a)
        f = lambda z: f'{st.median(z):.1f} [{min(z):.1f}-{max(z):.1f}]'
        if n == 'nativo':
            v = 'M menor' if max(b) < min(a) else 'M mayor' if min(b) > max(a) else 'sin separacion de rangos'; nota = v + ('  <- decide' if k == DECIDE else '')
            if k == DECIDE: veredicto = v
        else:
            ok = (0.98 <= q <= 1.02 and abs(st.median(b) - st.median(a)) <= 2) if Q == 'memoria' else 0.95 <= q <= 1.05
            nota = '(control) ' + ('dentro de la tolerancia' if ok else 'FUERA de la tolerancia') if k == DECIDE else '(control)'
            if k == DECIDE and not ok: valida = False
        print(f'{n + ", " + k:28}{f(a):>26}{f(b):>26}{q:8.3f}  {nota}')
print(f'\nveredicto {Q} (criterio fijado antes de medir): ' + (veredicto if valida else 'campana no valida (deriva en base o control)'))
