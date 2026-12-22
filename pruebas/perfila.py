#!/usr/bin/env python3
# Perfil de uso real: por cada ruta, instrucciones PHP ejecutadas por funcion en una visita ya caliente. Escribe /obra/uso.txt
# Necesita la biblioteca --cuenta y un solo proceso en 8602/8604 (HIJOS=1): los contadores son por proceso y se leen con otra peticion.
import subprocess, urllib.request
def pide(p, r):
    try: return urllib.request.urlopen(f'http://localhost:{p}{r}', timeout=300).read().decode(errors='replace')
    except urllib.error.HTTPError as e: return e.read().decode(errors='replace')
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
def hijos(f): h = open(f).read().strip(); return open(f'/proc/{h}/task/{h}/children').read().split()
assert len(hijos('/run/nativo.pid')) == 1, 'hace falta un solo proceso: HIJOS=1'
COL = ['entradas', 'instrucciones', 'llamadas', 'reentradas', 'a_zend', 'fines', 'salidas_vm', 'salidas_llamar']
out = []; T = [0] * 8; RT = 0
for l in open('/trabajo/pruebas/rutas.txt'):
    p, r = l.split()[:2]; p = int(p) + 1
    for k in range(2):
        if p == 8602: subprocess.run(DB, check=True)
        pide(8602, '/_cuenta.php') if k else None; pide(p, r)
    t = pide(8602, '/_cuenta.php'); out.append(t); v = [x.split() for x in t.splitlines() if not x.startswith('rt ')]
    rt = sum(int(x.split()[3]) for x in t.splitlines() if x.startswith('rt ')); RT += rt
    s = [sum(int(x[j + 1]) for x in v) for j in range(8)]; T = [a + b for a, b in zip(T, s)]
    print(f'{p} {r:40} funciones {len(v):6} llamadas {s[2]:9,} reentradas {s[3]:9,} instrucciones {s[1]:11,} a Zend {s[4] + rt:10,}')
assert len(hijos('/run/nativo.pid')) == 1
print('TOTAL ' + '  '.join(f'{n} {x:,}' for n, x in zip(COL, T)) + f'  a_zend_desde_rt {RT:,}')
open('/obra/uso.txt', 'w').write(''.join(out))
