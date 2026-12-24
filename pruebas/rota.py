#!/usr/bin/env python3
# rota.py <reinicios> <vueltas> [VAR=valor ...]: separa el efecto de cada variante del efecto del servidor (puesto) en que corre.
# Variantes (VARIANTES="P E L" por defecto): P = PHP-FPM oficial; E = con la extension, sin biblioteca; L = extension + biblioteca (LIB=, por defecto
#   /obra/sel68g.so); Po y Ps = P con el autoloader de Drupal optimizado y con el de siempre (OPMELT_CLASSMAP=opt|sin, pruebas/autoload-variantes.sh); K = E con la cache de llamadas por nombre (NATIVO_LLAMADAS=1); Eg = E con paginas de 2 MB (opmelt.paginas=2m), Et solo el codigo y Eo solo opcache; C = L cargada sin enlazar ninguna funcion (NATIVO_ENLAZA=no, diagnostico); Em y Ea = E con NATIVO_MARCADOR=si_hace_falta y con NATIVO_ACTIVA=si_hace_falta (experimento de colocacion en memoria); M = extension + otra biblioteca (LIB2=), para comparar dos bibliotecas.
# Puestos: base (8601/8603), control (8605/8606) y nativo (8602/8604), los tres en el mismo nucleo (FIJO), JIT apagado en todos.
# CALIBRA=1: la primera variante en los tres puestos (para ver cuanto difieren los puestos). Si no, cuadrado latino con tres variantes (a, b, c):
#   el reinicio k usa la rotacion k % 3, (base, control, nativo) = (a, b, c), (c, a, b), (b, c, a): cada variante pasa lo mismo por cada puesto y momento.
# Por reinicio y pagina, mediana de los cocientes emparejados vuelta a vuelta (como repite.py); por reinicio, media geometrica de las paginas; el resultado es
# la media geometrica de las tres rotaciones, con intervalo del 95 % remuestreando reinicios dentro de cada rotacion.
# Criterios fijados antes de medir. Con P E L, para E/P: «sin sobrecoste detectable» si el intervalo contiene 1 y su extremo superior es <= 1,02;
# «sobrecoste» si el extremo inferior es > 1; si no, «sin resolver». Con otras variantes, para cada una frente a la primera: «efecto» si el
# intervalo no contiene 1, «sin efecto detectable» si lo contiene; con L y M, tambien M/L (y si su extremo superior cumple el margen de 1,01).
import json, math, os, random, statistics as st, subprocess, sys, time
ORIG = sys.argv[:]; R, N = int(sys.argv[1]), int(sys.argv[2]); A = sys.argv[3:]; sys.argv = [sys.argv[0], '0', '0', '-'] + A
import repite as rp
assert not any(k.startswith('NATIVO_MUESTREA') for k in os.environ), 'el muestreador tiene que estar apagado al medir'
import variantes as va
from variantes import E, CAL, V, ROT, PUESTOS
crudo = va.cabecera(); crudo['orden'] = ORIG
res = []   # por reinicio: rotacion, {puesto: variante}, {pagina: {puesto: [cpu de cada vuelta]}}
for k in range(R):
    rot = ROT[k % len(ROT)]; v, e, info, H = va.arranca(rot); I = {p: va.ident(h) for p, h in H.items()}; T = {}; orden = {}
    for nom, w, r in rp.casos:
        T[nom] = {p: [] for p in PUESTOS}; orden[nom] = []
        for i in range(N):
            o = list(PUESTOS); random.shuffle(o); orden[nom].append(o)
            for p in o:
                if w == 0: subprocess.run(rp.DB, check=True)
                a = rp.cpu(H[p]); rp.pide(rp.S[p][w], r); T[nom][p].append(rp.cpu(H[p]) - a)
    assert {p: va.ident(rp.hijo(p)) for p in PUESTOS} == I, 'cambio algun trabajador durante la medida'
    crudo['reinicios'].append({'rotacion': rot, 'pid': I, 'info': info, 'entorno': {x: e.get(x, '') for x in va.ENTORNO},
                               'orden': orden, 'casos': T})
    res.append((k % len(ROT), v, T)); print(f'reinicio {k} {rot}', flush=True)
os.makedirs('/obra/datos', exist_ok=True); ruta = E.get('GUARDA') or time.strftime('/obra/datos/rota-%Y%m%d-%H%M%S.json')
json.dump(crudo, open(ruta, 'w')); print(f'datos de cada peticion: {ruta}')
def cociente(v, T, a, b, por_puesto=False):   # log del cociente a/b en un reinicio: por pagina, log de la mediana vuelta a vuelta
    inv = {x: p for p, x in v.items()}; pa, pb = (a, b) if por_puesto else (inv[a], inv[b])
    return {nom: math.log(st.median(x / y for x, y in zip(T[nom][pa], T[nom][pb]))) for nom in T}
def media(sel, porpag=None): g = {}; [g.setdefault(r, []).append(sum(d.values()) / len(d) if porpag is None else d[porpag]) for r, d in sel]; return math.exp(sum(st.mean(x) for x in g.values()) / len(g))
def estima(pares, porpag=None):   # pares: lista de (rotacion, {pagina: log}); media por rotacion y luego entre rotaciones
    m = lambda sel: media(sel, porpag)
    por = {}; [por.setdefault(r, []).append((r, d)) for r, d in pares]
    b = sorted(m([x for r in por for x in random.choices(por[r], k=len(por[r]))]) for _ in range(4000))
    return f'{m(pares):.3f} [{b[100]:.3f}-{b[3899]:.3f}]', b[100], b[3899]
def cuota(dx, dg):   # parte del ahorro de g que conserva x, (1 - x/P) / (1 - g/P), con los mismos reinicios remuestreados para los dos
    por = {}; [por.setdefault(r, []).append(i) for i, (r, _) in enumerate(dx)]
    c = lambda ix: (1 - media([dx[i] for i in ix])) / max(1e-9, 1 - media([dg[i] for i in ix]))   # sin ahorro de g el cociente no vale: el veredicto lo exige antes
    b = sorted(c([i for r in por for i in random.choices(por[r], k=len(por[r]))]) for _ in range(4000))
    return c(range(len(dx))), b[100], b[3899]
print(f'\n{"":24}' + ''.join(f'{x:>22}' for x in ['TODAS'] + [c[0] for c in rp.casos]))
if CAL:
    for a, b in (('control', 'base'), ('nativo', 'base'), ('nativo', 'control')):
        d = [(r, cociente(v, T, a, b, True)) for r, v, T in res]
        print(f'{"puesto " + a + "/" + b:24}' + ''.join(f'{estima(d, p)[0]:>22}' for p in [None] + [c[0] for c in rp.casos]))
else:
    ver = []
    for a, b in ((V[1], V[0]), (V[2], V[0]), (V[2], V[1])):
        d = [(r, cociente(v, T, a, b)) for r, v, T in res]; t, lo, hi = estima(d); pp = {c[0]: estima(d, c[0]) for c in rp.casos}   # cada intervalo, una vez
        print(f'{a + "/" + b:24}' + ''.join(f'{t if p is None else pp[p][0]:>22}' for p in [None] + [c[0] for c in rp.casos]))   # el mismo remuestreo que el veredicto
        if V == ['P', 'E', 'L'] and (a, b) == ('E', 'P'): ver.append(f'E/P: ' + ('sin sobrecoste detectable' if lo <= 1 <= hi and hi <= 1.02 else 'sobrecoste' if lo > 1 else 'sin resolver') + f' [{lo:.5f}-{hi:.5f}]')
        elif V[:2] == ['Ps', 'Po'] and (a, b) == ('Po', 'Ps'): ver.append('Po/Ps: ' + ('ahorra (extremo superior < 0,99)' if hi < 0.99 else 'no llega a 0,99') + f' [{lo:.5f}-{hi:.5f}]')   # autoloader optimizado
        elif V == ['P', 'E', 'K'] and (a, b) == ('K', 'P'): ver.append('K/P: ' + ('ahorra (extremo superior < 0,99)' if hi < 0.99 else 'no llega a 0,99') + f' [{lo:.5f}-{hi:.5f}]')
        elif V == ['P', 'E', 'K'] and (a, b) == ('K', 'E'): ver.append('K/E (efecto de la cache sola): ' + ('efecto' if not lo <= 1 <= hi else 'sin efecto detectable') + f' [{lo:.5f}-{hi:.5f}]' + (('; Drupal, margen K/E <= 1,01: ' + ('cumple' if hi <= 1.01 else 'no cumple')) if all(c[1] == 0 for c in rp.casos) else ''))
        elif V in (['P', 'Eg', 'Et'], ['P', 'Eg', 'Eo']) and (a, b) == (V[2], 'P'):   # una parte de las paginas de 2 MB frente al PHP oficial, y que parte del ahorro de Eg (medido en la misma tanda) conserva
            dg = [(r, cociente(v, T, 'Eg', 'P')) for r, v, T in res]; ghi = estima(dg)[2]; q, qlo, qhi = cuota(d, dg); fuera = [p for p in pp if pp[p][2] > 1]
            ver.append(f'{a}/P (' + ('solo el codigo' if a == 'Et' else 'solo opcache') + ' en paginas de 2 MB): ' + ('ahorra (extremo superior < 0,99)' if hi < 0.99 else 'no llega a 0,99') + f' [{lo:.5f}-{hi:.5f}]; ' + (f'conserva el {100 * q:.1f} % [{100 * qlo:.1f}-{100 * qhi:.1f}] del ahorro de Eg en esta tanda' if ghi < 1 else 'Eg no ahorra de forma clara en esta tanda (extremo superior >= 1): la parte conservada no se puede calcular')
                       + ('; regla de la opcion barata en tiempo (extremo superior < 0,99, Eg con ahorro claro y extremo inferior de la parte conservada >= 75 %): ' + ('cumple' if hi < 0.99 and ghi < 1 and qlo >= 0.75 else 'SIN CONCLUIR' if hi < 0.99 and (ghi >= 1 or q >= 0.75) else 'no cumple')) + '; por pagina: ' + ('extremo superior > 1,00 en ' + ', '.join(fuera) if fuera else 'extremo superior <= 1,00 en todas'))
        elif V in (['P', 'Eg', 'Et'], ['P', 'Eg', 'Eo']): ver.append(f'{a}/{b} (informativo): [{lo:.5f}-{hi:.5f}]')
        elif V != ['P', 'E', 'L']: ver.append(f'{a}/{b}: ' + ('sin efecto detectable' if lo <= 1 <= hi else 'efecto') + f' [{lo:.5f}-{hi:.5f}]' + (('; margen M/L <= 1,01: ' + ('cumple' if hi <= 1.01 else 'no cumple')) if (a, b) == ('M', 'L') else ''))
    for a, b in (('control', 'base'), ('nativo', 'base')):   # efecto de puesto, con las variantes equilibradas entre puestos
        d = [(r, cociente(v, T, a, b, True)) for r, v, T in res]
        print(f'{"puesto " + a + "/" + b:24}' + ''.join(f'{estima(d, p)[0]:>22}' for p in [None] + [c[0] for c in rp.casos]))
    if E.get('RECORRIDO') == '1': print('\nprueba de recorrido (RECORRIDO=1): pocos reinicios, estos intervalos no valen; sin veredicto')
    else: print(f'\nveredicto (criterio fijado antes de medir): {"; ".join(ver)}')
