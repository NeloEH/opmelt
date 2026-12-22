#!/usr/bin/env python3
# muestrea-rutas.py <rutas.txt> <max_rondas> [min_muestras]: pide cada ruta al servidor nativo (puerto+1) en rondas, con las caches de Drupal vaciadas antes de cada
# peticion como compara.py, hasta que todas las rutas tengan min_muestras en /obra/muestras.txt o se acabe el presupuesto de rondas (fijado antes de medir).
import collections, subprocess, sys, urllib.request, urllib.error
cons = "truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;"
rutas = [(int(p), r) for p, r in (l.split() for l in open(sys.argv[1]) if l.strip())]
maximo = int(sys.argv[2]); minimo = int(sys.argv[3]) if len(sys.argv) > 3 else 2000
def pide(p, r):
    try: x = urllib.request.urlopen(f"http://localhost:{p}{r}", timeout=120); x.read(); return x.status
    except urllib.error.HTTPError as e: e.read(); return e.code
def cuenta():
    n = collections.Counter()
    for l in open('/obra/muestras.txt', encoding='utf-8', errors='replace'):
        c = l.split('\t', 3)
        if c[0] in ('M', 'T'): n[c[1].split(' ', 1)[-1]] += 1 if c[0] == 'M' else int(c[2])   # la ruta puede llevar el puerto delante
    return n
for ronda in range(1, maximo + 1):
    for p, r in rutas:
        if p == 8601: subprocess.run(['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', cons], check=True)
        pide(p + 1, r)
    if ronda % 10 == 0:
        n = cuenta(); falta = [r for _, r in rutas if n[r] < minimo]   # una ruta pedida en dos sitios (/) suma los dos: el minimo real se revisa en bucles.py
        print(f"ronda {ronda}: menor {min(n[r] for _, r in rutas)} muestras; faltan {len(falta)} rutas", flush=True)
        if not falta: break
