#!/usr/bin/env python3
# cuenta-informe.py <uso-todas.txt> <uso-seleccion.txt> <carpeta C de la seleccion> : resumen de los contadores fieles (bibliotecas --cuenta, un solo proceso).
# uso-todas: perfil con todas las funciones en nativo (da el total de instrucciones PHP). uso-seleccion: perfil con la seleccion medida.
import collections, re, sys
COL = ['entradas', 'instrucciones', 'llamadas', 'reentradas', 'a_zend', 'fines', 'salidas_vm', 'salidas_llamar']
def lee(f):
    d = collections.defaultdict(lambda: [0] * 8); rt = 0
    for n, l in enumerate(open(f), 1):
        v = l.split()
        if v and v[0] == 'rt' and len(v) == 4: rt += int(v[3]); continue
        if len(v) != 9 or not all(x.isdigit() for x in v[1:]): sys.exit(f'{f}:{n}: linea con otro formato: {l.strip()[:80]}')
        for j in range(8): d[v[0]][j] += int(v[j + 1])
    return d, rt
todas, _ = lee(sys.argv[1]); sel, rt = lee(sys.argv[2])
ids = [m[1] for m in re.finditer(r'^\{0x\w+ull,0x\w+ull,E(\w+),', open(sys.argv[3] + '/tabla.c').read(), re.M)]
fuera = set(sel) - set(ids)
if fuera: sys.exit(f'{len(fuera)} funciones del perfil no estan en la seleccion (otra biblioteca?): {sorted(fuera)[:5]}')
nom = {ids[int(l.split()[0])]: l.split(' ', 1)[1].strip() for l in open(sys.argv[3] + '/nombres.txt')}
T = [sum(v[j] for v in todas.values()) for j in range(8)]; S = [sum(todas[i][j] for i in ids) for j in range(8)]
p = lambda a, b: f'{100 * a / max(b, 1):5.1f} %'
print(f'Funciones en la seleccion: {len(ids)}; ejecutadas: {sum(1 for i in ids if sel[i][1])}')
print('\n== Peso de la seleccion en todo lo ejecutado (perfil con todo en nativo)')
print(f'instrucciones PHP: {S[1]:,} de {T[1]:,} ({p(S[1], T[1])})')
print(f'llamadas PHP reales: {S[2]:,} de {T[2]:,} ({p(S[2], T[2])})')
print(f'entradas con reentradas (la medida antigua): {S[0]:,} de {T[0]:,} ({p(S[0], T[0])})')
Q = [sum(v[j] for v in sel.values()) for j in range(8)]; z = Q[4] + rt
print('\n== Que pasa dentro del codigo nativo de la seleccion (perfil con solo la seleccion)')
print(f'llamadas {Q[2]:,}   reentradas {Q[3]:,}   instrucciones {Q[1]:,} ({Q[1] / max(Q[2], 1):.1f} por llamada)')
print(f'resueltas en C: {Q[1] - z:,} ({p(Q[1] - z, Q[1])})   delegadas a Zend: {z:,} ({p(z, Q[1])}; desde el codigo {Q[4]:,}, desde las rutinas de apoyo {rt:,})')
print(f'vueltas al interprete: fin de la funcion {Q[5]:,}   para llamar {Q[7]:,}   por otra causa {Q[6]:,}')
mal = [i for i in ids if sel[i][2] + sel[i][3] != sel[i][5] + sel[i][6] + sel[i][7]]
print(f'comprobacion: entradas {Q[2] + Q[3]:,}, salidas {Q[5] + Q[6] + Q[7]:,}; funciones descuadradas: {len(mal)}')
if mal or Q[2] + Q[3] != Q[5] + Q[6] + Q[7] or Q[0] != Q[2] + Q[3]:
    for i in mal[:10]: print('  descuadre:', nom.get(i, i)[:80], sel[i])
    sys.exit('ERROR: las entradas no cuadran con las salidas (perfil interrumpido o contadores mal emitidos)')
print('\n== Funciones de la seleccion por instrucciones ejecutadas')
print(f"{'instr.':>10} {'llamadas':>9} {'reentr.':>8} {'a Zend':>7}  funcion")
for i in sorted(ids, key=lambda i: -sel[i][1])[:25]:
    v = sel[i]; print(f'{v[1]:10,} {v[2]:9,} {v[3]:8,} {p(v[4], v[1]):>7}  {nom.get(i, i)[:90]}')
