#!/usr/bin/env python3
# Perfil de uso real: por cada ruta, instrucciones PHP ejecutadas por funcion en una visita ya caliente. Escribe /obra/uso.txt
import subprocess, urllib.request
def pide(p, r):
    try: return urllib.request.urlopen(f'http://localhost:{p}{r}', timeout=300).read().decode(errors='replace')
    except urllib.error.HTTPError as e: return e.read().decode(errors='replace')
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
out = []; tot = ent = 0
for l in open('/trabajo/pruebas/rutas.txt'):
    p, r = l.split()[:2]; p = int(p) + 1
    for k in range(2):
        if p == 8602: subprocess.run(DB, check=True)
        pide(8602, '/_cuenta.php') if k else None; pide(p, r)
    t = pide(8602, '/_cuenta.php'); out.append(t); v = [x.split() for x in t.splitlines()]
    e, o = sum(int(x[1]) for x in v), sum(int(x[2]) for x in v); print(f'{p} {r:40} funciones {len(v):6} entradas {e:10,} instrucciones {o:11,}  por entrada {o / max(1, e):5.1f}')
open('/obra/uso.txt', 'w').write(''.join(out))
