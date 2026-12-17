#!/usr/bin/env python3
# Medicion que separa el ruido: reinicia los servidores R veces, porque cada proceso queda colocado en memoria de otra forma y eso cambia su velocidad.
# repite.py <reinicios> <vueltas> <biblioteca|-> [VAR=valor ...]   (variables para sirve.sh: FPM_JIT, FPM_NATIVO, JIT_OPC, BASE_EXTRA...)
# La columna «control» es el servidor 8605/8606: PHP normal otra vez salvo que se indique otra cosa en JIT_OPC o FPM_JIT.
import atexit, http.client, os, random, statistics as st, subprocess, sys, time
R, N, L = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]; E = dict(x.split('=', 1) for x in sys.argv[4:])
env = {**os.environ, 'FIJO': '2', 'JIT_OPC': '-d opcache.jit=disable', **E, 'HIJOS': '1'}
env['LIB'] = '' if L == '-' else f'/obra/{L}.so'
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
casos = [('Drupal portada', 0, '/'), ('Drupal login', 0, '/user/login'), ('WordPress portada', 1, '/'), ('WordPress busqueda', 1, '/?s=camino')]
if E.get('CASOS'): casos = [(x, int(x[0] == 'W'), x[1:]) for x in E['CASOS'].split()]   # CASOS='D/user/password W/?p=3': otras paginas (D, Drupal; W, WordPress)
S = {'base': (8601, 8603), 'control': (8605, 8606), 'nativo': (8602, 8604)}; PID = {'base': 'base', 'control': 'jit', 'nativo': 'nativo'}
def pide(p, r): c = http.client.HTTPConnection('localhost', p, timeout=100); c.request('GET', r, headers={'Host': f'localhost:{p}'}); x = c.getresponse(); x.read(); assert x.status == 200, (p, r, x.status)
def hijo(n): p = open(f'/run/{PID[n]}.pid').read().strip(); return open(f'/proc/{p}/task/{p}/children').read().split()[0]
def lee(h): return int(open(f'/proc/{h}/schedstat').read().split()[0]) / 1e6
def cpu(h):   # Drupal sigue trabajando despues de enviar la pagina: se espera a que el proceso quede parado, para contar tambien ese trabajo
    a = lee(h); q = 0
    while q < 3: time.sleep(.004); b = lee(h); q = q + 1 if b == a else 0; a = b
    return a
res = {c[0]: [] for c in casos}; os.sched_setaffinity(0, {8, 9, 10, 11})
# Un bucle vacio de prioridad minima impide que el nucleo se duerma o baje de frecuencia entre peticiones; PHP lo desplaza en cuanto tiene trabajo.
vela = subprocess.Popen(['taskset', '-c', env['FIJO'], 'chrt', '-i', '0', 'bash', '-c', 'while :; do :; done']); atexit.register(vela.kill)
for x in subprocess.run(['pgrep', 'nginx'], capture_output=True, text=True).stdout.split(): subprocess.run(['taskset', '-cp', '4-7', x], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for k in range(R):
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL); subprocess.run(['sleep', '1'])
    for n in S:
        for nom, w, r in casos:
            for _ in range(3): pide(S[n][w], r)
    H = {n: hijo(n) for n in S}
    for nom, w, r in casos:
        T = {n: [] for n in S}
        for i in range(N):
            o = list(S); random.shuffle(o)
            for n in o:
                if w == 0: subprocess.run(DB, check=True)
                a = cpu(H[n]); pide(S[n][w], r); T[n].append(cpu(H[n]) - a)
        # Cociente vuelta a vuelta: las tres peticiones van seguidas y comparten la frecuencia que tenga el procesador en ese momento.
        q = lambda a, b: st.median(x / y for x, y in zip(T[a], T[b])); res[nom].append((st.median(T['base']), q('control', 'base'), q('nativo', 'base'), q('nativo', 'control')))
def ic(v):   # mediana e intervalo del 95 % por remuestreo
    b = sorted(st.median(random.choices(v, k=len(v))) for _ in range(4000)); return f'{st.median(v):.3f} [{b[100]:.3f}-{b[3899]:.3f}]'
print(f"{'':20}{'PHP ms':>8}{'control/PHP':>24}{'nativo/PHP':>24}{'nativo/control':>24}")
G = {'c': [], 'n': [], 'nc': []}
for nom, v in res.items():
    _, c, n, nc = zip(*v)
    G['c'].append(c); G['n'].append(n); G['nc'].append(nc); print(f"{nom:20}{st.median(x[0] for x in v):8.1f}{ic(c):>24}{ic(n):>24}{ic(nc):>24}", flush=True)
g = {k: [st.geometric_mean(x) for x in zip(*v)] for k, v in G.items()}; print(f"{'MEDIA':28}{ic(g['c']):>24}{ic(g['n']):>24}{ic(g['nc']):>24}")
