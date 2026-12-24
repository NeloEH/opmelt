#!/usr/bin/env python3
# memoria-paginas.py [VAR=valor ...]: memoria de tres variantes (VARIANTES=P E Eg) por pagina, con las mismas paginas y servidores que rota.py:
#   - pico de memoria de PHP en cada peticion (memory_get_peak_usage() al terminar, desde un auto_prepend_file fuera del sitio: docker/sirve.sh con PICO=1);
#   - memoria residente del trabajador (VmRSS y VmHWM de /proc) y PSS de todo el servidor (maestro y trabajadores) al terminar.
# Tres rotaciones, para que cada variante pase por cada servidor. PETICIONES=10 por pagina y servidor. Las paginas de Drupal se piden con la cache vaciada.
import json, os, statistics as st, subprocess, sys
ORIG = sys.argv[:]; sys.argv = [sys.argv[0], '0', '0', '-'] + sys.argv[1:]
import repite as rp
rp.env['PICO'] = '1'
import variantes as va
N = int(va.E.get('PETICIONES', 10)); V = va.V; PUESTOS = va.PUESTOS
pico = {x: {c[0]: [] for c in rp.casos} for x in V}; res = {x: [] for x in V}; crudo = {'orden': ORIG, 'variantes': V, 'rotaciones': []}

def pss(p):   # PSS del maestro de ese servidor y todos sus trabajadores (KB): la memoria compartida se reparte, no se cuenta dos veces
    m = open('/run/' + {'base': 'base', 'control': 'jit', 'nativo': 'nativo'}[p] + '.pid').read().strip()
    hs = [m] + subprocess.run(['ps', '--ppid', m, '-o', 'pid='], capture_output=True, text=True).stdout.split()
    return sum(int(l.split()[1]) for h in hs for l in open(f'/proc/{h}/smaps_rollup') if l.startswith('Pss:'))
grupo = {x: [] for x in V}
def status(h): d = dict(l.split(':', 1) for l in open(f'/proc/{h}/status')); return int(d['VmRSS'].split()[0]), int(d['VmHWM'].split()[0])
for rot in va.ROT:
    v, e, info, H = va.arranca(rot)
    log = {p: f'/obra/picos/{H[p]}.log' for p in PUESTOS}
    for p in PUESTOS: assert os.path.exists(log[p]), (p, 'el trabajador no apunto su pico al calentar'); open(log[p], 'r+').truncate()   # vaciado (es de www-data): quedan solo las peticiones de abajo
    pedidas = {p: [] for p in PUESTOS}
    for nom, w, r in rp.casos:
        for i in range(N):
            for p in PUESTOS:
                if w == 0: subprocess.run(rp.DB, check=True)
                rp.pide(rp.S[p][w], r); pedidas[p].append(nom)
    lee = lambda: {p: [int(l) for l in open(log[p]) if l.strip()] for p in PUESTOS}
    for _ in range(100):   # por si la ultima peticion aun no ha terminado del todo
        leidas = lee()
        if all(len(leidas[p]) >= len(pedidas[p]) for p in PUESTOS): break
        rp.time.sleep(.05)
    rp.time.sleep(3)   # reposo antes de la memoria residente y el PSS
    for p in PUESTOS:
        assert len(leidas[p]) == len(pedidas[p]), (p, 'el registro no tiene todas las peticiones', len(leidas[p]), len(pedidas[p]))
        for nom, b in zip(pedidas[p], leidas[p]): pico[v[p]][nom].append(b)
        res[v[p]].append(status(H[p])); grupo[v[p]].append(pss(p))
    crudo['rotaciones'].append({'rotacion': rot, 'pid': H, 'picos': leidas, 'paginas': pedidas, 'residente_kb': {p: status(H[p]) for p in PUESTOS}, 'pss_servidor_kb': {p: pss(p) for p in PUESTOS}})
    print(f'rotacion {rot}', flush=True)
if va.E.get('GUARDA'): json.dump(crudo, open(va.E['GUARDA'], 'w'))
print(f'\npico de memoria de PHP por peticion (mediana, KB; entre parentesis, frente a {V[0]})')
print(f'{"":30}' + ''.join(f'{x:>22}' for x in V))
for nom, w, r in rp.casos:
    m = {x: st.median(pico[x][nom]) for x in V}
    print(f'{nom:30}' + ''.join(f'{m[x] / 1024:>12.1f} ({m[x] / m[V[0]]:.4f})' for x in V))
print(f'\npico de memoria de PHP por peticion (maximo, KB)')
for nom, w, r in rp.casos: print(f'{nom:30}' + ''.join(f'{max(pico[x][nom]) / 1024:>22.1f}' for x in V))
mal = [c[0] for c in rp.casos if st.median(pico[V[-1]][c[0]]) > st.median(pico[V[0]][c[0]])]
print(f'\ncriterio de memoria ({V[-1]} <= {V[0]} en la mediana del pico de cada pagina): ' + ('cumple' if not mal else 'NO cumple en ' + ', '.join(mal)))
tot = {x: sum(st.median(pico[x][c[0]]) for c in rp.casos) for x in V}
print(f'{"suma de las paginas":30}' + ''.join(f'{tot[x] / 1024:>12.1f} ({tot[x] / tot[V[0]]:.4f})' for x in V))
print('\nmemoria residente del trabajador al terminar (mediana de las rotaciones, KB): VmRSS / VmHWM')
for x in V: print(f'{x:6} {st.median(a for a, b in res[x]):>10.0f} / {st.median(b for a, b in res[x]):>10.0f}')
print('\nPSS del servidor (maestro y trabajadores) al terminar (mediana de las rotaciones, KB)')
for x in V: print(f'{x:6} {st.median(grupo[x]):>10.0f} ({st.median(grupo[x]) / st.median(grupo[V[0]]):.4f})')
