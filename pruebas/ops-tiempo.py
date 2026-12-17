#!/usr/bin/env python3
# ops-tiempo.py <segundos> : en que instrucciones PHP se va el tiempo del interprete. Antes: ENV_NATIVO="NATIVO_MANEJADORES=<mayor numero de c-web/manejadores.txt + 1>" LIB= USUARIO=root FIJO=2 HIJOS=1 bash docker/sirve.sh nativo
import bisect, collections, http.client, json, re, subprocess, sys, time
seg = float(sys.argv[1])
def pide(p, r): c = http.client.HTTPConnection('localhost', p, timeout=100); c.request('GET', r, headers={'Host': f'localhost:{p}'}); return c.getresponse().read()
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
nom = {int(l.split()[0]): l.split()[1] for l in open('/obra/c-web/manejadores.txt')}
d = json.loads(pide(8602, f'/_direcciones.php?n={max(nom) + 1}')); dirs = sorted((v, nom[i]) for i, v in enumerate(d) if i in nom); ks = [x[0] for x in dirs]
p = open('/run/nativo.pid').read().strip(); h = open(f'/proc/{p}/task/{p}/children').read().split()[0]; G = collections.Counter(); TT = 0
for w, r, n in ((0, '/', 'Drupal portada'), (0, '/user/login', 'Drupal login'), (1, '/', 'WordPress portada'), (1, '/?s=camino', 'WordPress busqueda')):
    for _ in range(3): pide((8602, 8604)[w], r)
    q = subprocess.Popen(['perf', 'record', '-q', '-F', '1999', '-e', 'cpu-clock', '-p', h, '-o', '/tmp/o.data'], stderr=subprocess.DEVNULL); t = time.time()
    while time.time() - t < seg:
        if w == 0: subprocess.run(DB)
        pide((8602, 8604)[w], r)
    q.send_signal(2); q.wait(); c = collections.Counter(); T = 0
    for l in subprocess.run(['perf', 'script', '-i', '/tmp/o.data', '-F', 'ip,sym'], capture_output=True, text=True).stdout.splitlines():
        v = l.split(); T += 1
        if len(v) > 1 and v[1].startswith('execute_ex'): k = bisect.bisect_right(ks, int(v[0], 16)) - 1; c[dirs[k][1] if k >= 0 else 'entrada'] += 1
    print(f'== {n}: interprete {100 * sum(c.values()) / T:.1f} % de {T} muestras'); TT += 1
    for k, v in c.items(): G[k] += v / T * 100
print('== media de las cuatro, % del tiempo total de la pagina')
for k, v in G.most_common(45): print(f'  {v / TT:6.2f}  {k}')
