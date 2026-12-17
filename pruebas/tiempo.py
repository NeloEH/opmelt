#!/usr/bin/env python3
# tiempo.py <base|nativo|jit> <segundos> [simbolos] : reparto del tiempo real de procesador (perf, reloj de CPU) en las cuatro paginas de medida.
import collections, http.client, re, subprocess, sys, time
n, seg = sys.argv[1], float(sys.argv[2]); top = int(sys.argv[3]) if len(sys.argv) > 3 else 40
P = {'base': (8601, 8603), 'nativo': (8602, 8604), 'jit': (8605, 8606)}[n]
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
def pide(p, r): c = http.client.HTTPConnection('localhost', p, timeout=100); c.request('GET', r, headers={'Host': f'localhost:{p}'}); c.getresponse().read()
p = open(f'/run/{n}.pid').read().strip(); h = open(f'/proc/{p}/task/{p}/children').read().split()[0]
for w, r, nom in ((0, '/', 'Drupal portada'), (0, '/user/login', 'Drupal login'), (1, '/', 'WordPress portada'), (1, '/?s=camino', 'WordPress busqueda')):
    for _ in range(3): pide(P[w], r)
    q = subprocess.Popen(['perf', 'record', '-q', '-F', '1999', '-e', 'cpu-clock', '-p', h, '-o', '/tmp/t.data'], stderr=subprocess.DEVNULL); t = time.time()
    while time.time() - t < seg:
        if w == 0: subprocess.run(DB)
        pide(P[w], r)
    q.send_signal(2); q.wait()
    o = subprocess.run(['perf', 'report', '-i', '/tmp/t.data', '--stdio', '-F', 'overhead,dso,symbol', '--percent-limit', '0.02'], capture_output=True, text=True).stdout
    g = collections.Counter(); s = []
    for l in o.splitlines():
        m = re.match(r'\s*([\d.]+)%\s+(\S+)\s+\[(.)\]\s+(.*\S)', l)
        if not m: continue
        v, ob, k, f = float(m[1]), m[2], m[3], m[4]
        c = 'nucleo Linux' if k == 'k' else 'interprete (execute_ex)' if f.startswith('execute_ex') else 'manejadores ZEND_*' if '_HANDLER' in f else 'nativo generado' if re.match(r'F[0-9a-f]{16}|P[0-9a-f]{16}|r_', f) else 'motor PHP' if 'php-fpm' in ob else ob
        g[c] += v; s.append((v, c, f))
    print(f'== {n} {nom}'); [print(f'  {v:6.1f} %  {k}') for k, v in g.most_common(9)]
    if top: [print(f'     {v:6.2f}  {c[:14]:14} {f[:60]}') for v, c, f in s[:top]]
