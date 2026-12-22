#!/usr/bin/env python3
# memoria.py <reinicios> <peticiones> <biblioteca|-> [VAR=valor ...]: memoria fisica de cada servidor de repite.py (maestro + 4 trabajadores) tras servir
# las 4 paginas. Suma de /proc/<pid>/smaps_rollup: PSS (lo compartido, repartido), USS (privado: Private_Clean + Private_Dirty) y RSS, en MB;
# y cuanto esta en paginas de 2 MB (AnonHugePages + ShmemPmdMapped + FilePmdMapped) sumado por proceso: lo compartido cuenta varias veces, no es memoria fisica unica.
# Las mismas variables que repite.py.
import json, os, statistics as st, subprocess, sys, time
R, N, L = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
sys.argv = [sys.argv[0], '0', '0', L] + sys.argv[4:]
import repite as rp
rp.env['HIJOS'] = rp.E.get('HIJOS', '4')
def lee(p):
    d = {}
    for l in open(f'/proc/{p}/smaps_rollup'):
        x = l.split()
        if len(x) == 3 and x[2] == 'kB': d[x[0][:-1]] = int(x[1]) / 1024
    return d
res = {n: [] for n in rp.S}; crudos = {}
for k in range(R):
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=rp.env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); time.sleep(1)
    for _ in range(N):
        for n in rp.S:
            for nom, w, r in rp.casos:
                if w == 0: subprocess.run(rp.DB, check=True)
                rp.pide(rp.S[n][w], r)
    time.sleep(1)
    for n in rp.S:
        m = open(f'/run/{rp.PID[n]}.pid').read().strip(); h = open(f'/proc/{m}/task/{m}/children').read().split()
        if len(h) != int(rp.env['HIJOS']): sys.exit(f'{n}: {len(h)} trabajadores, se esperaban {rp.env["HIJOS"]}')
        ident = lambda: [(p, open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split()[19]) for p in [m] + h]   # PID y momento de arranque
        try: antes = ident(); d = [lee(p) for p in [m] + h]; despues = ident()   # cada proceso se lee una sola vez
        except FileNotFoundError: sys.exit(f'{n}: un proceso termino mientras se leia')
        if antes != despues or open(f'/proc/{m}/task/{m}/children').read().split() != h: sys.exit(f'{n}: cambiaron los procesos mientras se leian')
        t = {c: sum(x.get(c, 0) for x in d) for c in ('Pss', 'Rss', 'Private_Clean', 'Private_Dirty', 'AnonHugePages', 'ShmemPmdMapped', 'FilePmdMapped', 'Pss_Shmem')}
        w = [x.get('Pss', 0) for x in d[1:]]   # PSS de cada trabajador: si la carga no se reparte igual, se ve aqui
        crudos.setdefault(n, []).append({'reinicio': k, 'procesos': antes, 'smaps_rollup': d})
        res[n].append((t['Pss'], t['Private_Clean'] + t['Private_Dirty'], t['Rss'], t['AnonHugePages'] + t['ShmemPmdMapped'] + t['FilePmdMapped'], t['Pss_Shmem'], len(h), min(w), max(w)))
    rp.comprueba(k)   # despues de leer la memoria: la biblioteca que esta cargada de verdad (o ninguna), con funciones enlazadas
    print(f'reinicio {k}', flush=True)
os.makedirs('/obra/datos', exist_ok=True); ruta = rp.E.get('GUARDA') or time.strftime('/obra/datos/memoria-%Y%m%d-%H%M%S.json')
json.dump({'orden': sys.argv, 'variables': rp.E, 'entorno': {x: rp.env.get(x, '') for x in ('JIT_OPC', 'ENV_BASE', 'ENV_JIT', 'ENV_NATIVO', 'BASE_EXTRA', 'NATIVO_EXTRA', 'LIB', 'HIJOS', 'FIJO')}, 'crudos': crudos, 'info': [r['info'] for r in rp.crudo['reinicios']]}, open(ruta, 'w'))
print(f'datos de cada proceso: {ruta}')
print(f"{'MB, mediana':22}{'PSS':>9}{'USS':>9}{'RSS':>9}{'en 2 MB':>9}{'PSS shm':>9}  procesos  PSS por trabajador, min-max")
for n, v in res.items():
    print(f'{n:22}' + ''.join(f'{st.median(x[i] for x in v):9.1f}' for i in range(5)) + f'  1 + {v[0][5]}     {st.median(x[6] for x in v):.1f}-{st.median(x[7] for x in v):.1f}   (por reinicio PSS: ' + ' '.join(f'{x[0]:.0f}' for x in v) + ')')
