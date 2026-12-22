#!/usr/bin/env python3
# Varios usuarios a la vez: carga.py <rondas> <segundos> <usuarios,...> [VAR=valor ...]   (variables para sirve.sh, p. ej. MOTOR=lto)
# Compara PHP normal (8601/8603) con el servidor «nativo» (8602/8604), 4 procesos cada uno, en los nucleos 0-3, por turnos y nunca a la vez.
# Por cada ronda reinicia los servidores. Da peticiones por segundo, mediana y p95 de la espera, y procesador por peticion (todos los procesos de FPM).
import concurrent.futures as cf, http.client, os, random, statistics as st, subprocess, sys, threading, time
R, T, U = int(sys.argv[1]), float(sys.argv[2]), [int(x) for x in sys.argv[3].split(',')]
env = {**os.environ, 'HIJOS': '4', 'FIJO': '0-3', **dict(x.split('=', 1) for x in sys.argv[4:])}
casos = [(0, '/'), (0, '/user/login'), (1, '/'), (1, '/?s=camino')]
S = {'PHP': ((8601, 8603), 'base'), 'Opmelt': ((8602, 8604), 'nativo')}
os.sched_setaffinity(0, {8, 9, 10, 11})
for x in subprocess.run(['pgrep', 'nginx'], capture_output=True, text=True).stdout.split(): subprocess.run(['taskset', '-cp', '4-7', x], capture_output=True)
def pide(p, r):
    c = http.client.HTTPConnection('localhost', p, timeout=100); t = time.perf_counter(); c.request('GET', r); x = c.getresponse(); x.read()
    assert x.status == 200, (p, r, x.status); return time.perf_counter() - t
def cpu(pidf):   # milisegundos de procesador de todos los procesos hijos del FPM
    p = open(pidf).read().strip(); return sum(int(open(f'/proc/{h}/schedstat').read().split()[0]) for h in open(f'/proc/{p}/task/{p}/children').read().split()) / 1e6
def carga(puertos, u):
    fin = time.perf_counter() + T; esp = []; m = threading.Lock()
    def usuario(k):
        g = random.Random(k)
        while time.perf_counter() < fin:
            w, r = g.choice(casos); d = pide(puertos[w], r)
            with m: esp.append(d)
    with cf.ThreadPoolExecutor(u) as ex: list(ex.map(usuario, range(u)))
    return esp
res = {(n, u): {'rps': [], 'p50': [], 'p95': [], 'cpu': []} for n in S for u in U}
for k in range(R):
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=env, capture_output=True); time.sleep(1)
    for n, (pu, pf) in S.items():
        for w, r in casos:
            for _ in range(5): pide(pu[w], r)
    for u in U:
        for n in (list(S) if k % 2 == 0 else list(S)[::-1]):
            pu, pf = S[n]; c0 = cpu(f'/run/{pf}.pid'); t0 = time.perf_counter(); e = carga(pu, u); t1 = time.perf_counter(); time.sleep(.5); c1 = cpu(f'/run/{pf}.pid')
            e.sort(); q = res[(n, u)]; q['rps'].append(len(e) / (t1 - t0)); q['p50'].append(e[len(e) // 2] * 1000); q['p95'].append(e[int(len(e) * .95)] * 1000); q['cpu'].append((c1 - c0) / len(e))
    print(f'ronda {k + 1}/{R}', flush=True)
print(f"{'usuarios':>9} {'servidor':>8} {'peticiones/s':>13} {'mediana ms':>11} {'p95 ms':>8} {'CPU ms/pet':>11}")
for u in U:
    for n in S:
        q = res[(n, u)]; print(f"{u:9} {n:>8} {st.median(q['rps']):13.1f} {st.median(q['p50']):11.1f} {st.median(q['p95']):8.1f} {st.median(q['cpu']):11.1f}")
    a, b = res[('PHP', u)], res[('Opmelt', u)]
    print(f"{'':9} {'Opmelt/PHP':>8} {st.median(b['rps']) / st.median(a['rps']):10.3f}  {st.median(b['p50']) / st.median(a['p50']):11.3f} {st.median(b['p95']) / st.median(a['p95']):8.3f} {st.median(b['cpu']) / st.median(a['cpu']):11.3f}")
