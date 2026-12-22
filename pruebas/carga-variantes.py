#!/usr/bin/env python3
# carga-variantes.py <rondas> <segundos> [VAR=valor ...]: rendimiento bajo carga con varios trabajadores, una variante cada vez en el servidor nativo (8602/8604).
# Variantes VARIANTES_CARGA (por defecto «P E L M»; L = LIB=, M = LIB2=, como en rota.py); trabajadores HIJOS_LISTA («1 2 4»); por cada numero de
# trabajadores h, clientes CONC_X («1 2»: h y 2h clientes, carga moderada y saturacion). Cada cliente repite en bucle las 4 paginas (Drupal con sus
# caches calientes, como un sitio real) durante <segundos>, tras 3 s de calentamiento.
# Procesadores: PHP en la primera mitad de los permitidos (todos sus trabajadores), nginx en el siguiente cuarto y el cliente en el ultimo.
# Por celda: peticiones/s, CPU de PHP por peticion (maestro + trabajadores, de schedstat), latencias p50/p95/p99, errores y PSS al final;
# y de la maquina, robo (steal) y presion de CPU. Orden equilibrado: la ronda r rota las variantes r posiciones y las invierte en las rondas impares.
# Criterio fijado antes de medir: por celda y frente a P (y M/L), media geometrica por ronda del cociente de CPU por peticion, con intervalo del 95 %
# remuestreando rondas; «efecto» si no contiene 1, si no «sin efecto detectable». Igual con peticiones/s en saturacion.
import json, math, multiprocessing as mp, os, random, statistics as st, subprocess, sys, time
ORIG = sys.argv[:]; R, T = int(sys.argv[1]), float(sys.argv[2]); A = sys.argv[3:]
sys.argv = [sys.argv[0], '0', '0', '-'] + [x for x in A if not x.startswith('VARIANTES=')] + ['VARIANTES=E L M']
C = sorted(os.sched_getaffinity(0))   # antes de importar repite.py, que fija este proceso a los procesadores del cliente
import repite as rp
import variantes as va
E = rp.E; VC = E.get('VARIANTES_CARGA', 'P E L M').split(); HL = [int(x) for x in E.get('HIJOS_LISTA', '1 2 4').split()]; CX = [int(x) for x in E.get('CONC_X', '1 2').split()]
assert all(x in va.DEF for x in VC) and ('L' not in VC or os.path.exists(va.LIB)) and ('M' not in VC or os.path.exists(va.LIB2)), VC
n = len(C); PHP, NGX, CLI = C[:n // 2], C[n // 2:n // 2 + max(1, n // 4)], C[n // 2 + max(1, n // 4):] or C[-1:]
assert max(HL) <= len(PHP), f'{max(HL)} trabajadores y solo {len(PHP)} procesadores para PHP'
os.sched_setaffinity(0, set(CLI))
PAG = [(8602, '/'), (8602, '/user/login'), (8604, '/'), (8604, '/?s=camino')]
def cliente(fin, q, semilla):
    random.seed(semilla); lat = []; err = 0; i = random.randrange(len(PAG)); c = {}
    while time.time() < fin:
        p, r = PAG[i % len(PAG)]; i += 1; t = time.perf_counter()
        try:
            if p not in c: c[p] = rp.http.client.HTTPConnection('localhost', p, timeout=30)
            c[p].request('GET', r, headers={'Host': f'localhost:{p}'}); x = c[p].getresponse(); x.read()
            if x.status != 200: err += 1
            else: lat.append(1000 * (time.perf_counter() - t))
        except Exception: err += 1; c.pop(p, None)
    q.put((lat, err))
def grupo(): m = open('/run/nativo.pid').read().strip(); return [m] + open(f'/proc/{m}/task/{m}/children').read().split()
def cpu_php(g): return sum(rp.lee(p) for p in g)
def steal(): x = open('/proc/stat').readline().split(); return int(x[8]) if len(x) > 8 else 0
def presion(): return float(open('/proc/pressure/cpu').readline().split()[4].split('=')[1]) if os.path.exists('/proc/pressure/cpu') else None
def pss(g): return sum(int(l.split()[1]) for p in g for l in open(f'/proc/{p}/smaps_rollup') if l.startswith('Pss:')) / 1024
def tanda(k, s):   # k clientes durante s segundos; devuelve todo lo medido
    g = grupo(); q = mp.Queue(); fin = time.time() + s; c0, s0, p0, t0 = cpu_php(g), steal(), presion(), time.time()
    ps = [mp.Process(target=cliente, args=(fin, q, random.random())) for _ in range(k)]; [p.start() for p in ps]
    res = [q.get() for _ in ps]; [p.join() for p in ps]; dt = time.time() - t0
    assert grupo() == g, 'cambiaron los procesos de PHP durante la medida'
    lat = sorted(x for l, _ in res for x in l); err = sum(e for _, e in res); q99 = lambda f: lat[min(len(lat) - 1, int(f * len(lat)))] if lat else None
    return {'peticiones': len(lat), 'errores': err, 'segundos': dt, 'por_s': len(lat) / dt, 'cpu_ms_por_peticion': (cpu_php(g) - c0) / max(1, len(lat)),
            'p50': q99(.5), 'p95': q99(.95), 'p99': q99(.99), 'steal_ticks': steal() - s0, 'presion_cpu_total_us': (presion() - p0) if p0 is not None else None, 'pss_mb': pss(g)}
crudo = va.cabecera(); crudo.update({'orden': ORIG, 'variantes_carga': VC, 'hijos': HL, 'conc_x': CX, 'cpus': {'php': PHP, 'nginx': NGX, 'cliente': CLI}, 'celdas': []})
ruta = E.get('GUARDA') or time.strftime('/obra/datos/carga-%Y%m%d-%H%M%S.json'); os.makedirs(os.path.dirname(ruta), exist_ok=True)
for r in range(R):
    o = VC[r % len(VC):] + VC[:r % len(VC)]; o = o[::-1] if r % 2 else o
    for h in HL:
        for v in o:
            _, e = va.entorno((v, v, v)); e.update({'HIJOS': str(h), 'FIJO': ','.join(map(str, PHP))})
            subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=e, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); time.sleep(1)
            for x in subprocess.run(['pgrep', 'nginx'], capture_output=True, text=True).stdout.split(): subprocess.run(['taskset', '-cp', ','.join(map(str, NGX)), x], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            tanda(h, 3)   # calentar todos los trabajadores
            info = va.comprueba({'nativo': v})['nativo']
            for x in CX:
                m = tanda(h * x, T); crudo['celdas'].append({'ronda': r, 'variante': v, 'hijos': h, 'clientes': h * x, 'info': info, **m})
                print(f"ronda {r} {v} h={h} c={h * x}: {m['por_s']:.1f}/s, {m['cpu_ms_por_peticion']:.2f} ms CPU, p95 {m['p95'] or 0:.1f} ms, errores {m['errores']}", flush=True)
            json.dump(crudo, open(ruta, 'w'))
print(f'datos de cada celda: {ruta}')
def ic(pares):   # pares: cocientes por ronda; media geometrica e intervalo del 95 % remuestreando rondas
    g = lambda z: math.exp(st.mean(math.log(x) for x in z)); b = sorted(g(random.choices(pares, k=len(pares))) for _ in range(4000))
    return g(pares), b[100], b[3899]
cel = {(c['ronda'], c['variante'], c['hijos'], c['clientes']): c for c in crudo['celdas']}
pares = [(a, 'P') for a in VC if a != 'P' and 'P' in VC] + ([('M', 'L')] if {'L', 'M'} <= set(VC) else [])
ver = []
print(f"\n{'':10}{'clientes':>9}" + ''.join(f'{a + "/" + b + " CPU/pet":>28}' for a, b in pares) + ''.join(f'{a + "/" + b + " pet/s":>28}' for a, b in pares))
for h in HL:
    for x in CX:
        k = h * x; fila = f'{"h=" + str(h):10}{k:>9}'
        for med in ('cpu_ms_por_peticion', 'por_s'):
            for a, b in pares:
                z = [cel[(r, a, h, k)][med] / cel[(r, b, h, k)][med] for r in range(R) if cel[(r, b, h, k)][med]]
                t, lo, hi = ic(z); fila += f'{f"{t:.3f} [{lo:.3f}-{hi:.3f}]":>28}'
                if med == 'cpu_ms_por_peticion' or x == max(CX): ver.append(f'h={h} c={k} {a}/{b} {"CPU/pet" if med != "por_s" else "pet/s"}: ' + ('sin efecto detectable' if lo <= 1 <= hi else 'efecto') + f' [{lo:.4f}-{hi:.4f}]')
        print(fila)
print('\nmedianas por variante (p95 ms, errores, PSS MB):')
for h in HL:
    for x in CX:
        k = h * x; print(f'  h={h} c={k}: ' + '; '.join(f"{v} p95 {st.median(cel[(r, v, h, k)]['p95'] or 0 for r in range(R)):.1f} err {sum(cel[(r, v, h, k)]['errores'] for r in range(R))} PSS {st.median(cel[(r, v, h, k)]['pss_mb'] for r in range(R)):.0f}" for v in VC))
print(f"steal total: {sum(c['steal_ticks'] for c in crudo['celdas'])} ticks")
if E.get('RECORRIDO') == '1': print('\nprueba de recorrido (RECORRIDO=1): sin veredicto')
else: print('\nveredicto (criterio fijado antes de medir):\n  ' + '\n  '.join(ver))
