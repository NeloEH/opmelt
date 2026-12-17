#!/usr/bin/env python3
# Mide tiempo y CPU de PHP por peticion, intercalando los tres servidores. bench.py [vueltas]
import glob, os, statistics as st, subprocess, sys, time, http.client
N = int(sys.argv[1]) if len(sys.argv) > 1 else 40
def hijos(n):
    p = open(f'/run/{n}.pid').read().strip(); return open(f'/proc/{p}/task/{p}/children').read().split()
def cpu(n): return sum(sum(map(int, open(f'/proc/{h}/stat').read().rsplit(')', 1)[1].split()[11:13])) for h in hijos(n)) * 1000 / os.sysconf('SC_CLK_TCK')
def schedcpu(n): return sum(int(open(f'/proc/{h}/schedstat').read().split()[0]) for h in hijos(n)) / 1e6
def pide(p, r):
    c = http.client.HTTPConnection('localhost', p, timeout=100); t = time.perf_counter(); c.request('GET', r, headers={'Host': f'localhost:{p}'}); x = c.getresponse(); b = x.read(); return (time.perf_counter() - t) * 1000, x.status, len(b)
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
casos = [('Drupal portada, sin cache', 0, '/', 1), ('Drupal articulo, sin cache', 0, '/node/1', 1), ('Drupal login, sin cache', 0, '/user/login', 1), ('Drupal portada, con cache', 0, '/', 0), ('WordPress portada', 1, '/', 0), ('WordPress articulo', 1, '/montana', 0), ('WordPress busqueda', 1, '/?s=camino', 0)]
if len(sys.argv) > 2: casos = [casos[0], casos[2], casos[4], casos[6]]
S = [('base', (8601, 8603)), ('jit', (8605, 8606)), ('nativo', (8602, 8604))]
print(f"{'':32}" + ''.join(f'{n+" ms":>12}{"cpu":>8}' for n, _ in S) + '   nativo/PHP (cpu)  jit/PHP (cpu)')
for nom, w, r, vacia in casos:
    if r == '/montana': r = '/?p=5&preview=x' if False else '/?author=1'; nom = 'WordPress archivo de autor'
    T = {n: [] for n, _ in S}; C = {n: [] for n, _ in S}
    for k in range(N + 3):
        for n, p in S[k % 3:] + S[:k % 3]:
            if vacia: subprocess.run(DB, check=True)
            a = schedcpu(n); t, s, l = pide(p[w], r); b = schedcpu(n)
            if k >= 3: T[n].append(t); C[n].append(b - a)
    q = lambda v: st.mean(sorted(v)[:max(1, len(v) // 2)])
    m = {n: (q(T[n]), q(C[n])) for n, _ in S}   # media de la mitad mas rapida
    print(f'{nom:32}' + ''.join(f'{m[n][0]:12.1f}{m[n][1]:8.1f}' for n, _ in S) + f"   {m['nativo'][1]/m['base'][1]:10.2f} {m['jit'][1]/m['base'][1]:16.2f}   {s} {l}")
