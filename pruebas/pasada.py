#!/usr/bin/env python3
# pasada.py <lista> <carpeta> [hilos]: pide cada ruta de la lista (lineas «puerto ruta», como rutas.txt) al puerto+1, el servidor nativo, con varios hilos a
# la vez (4 por defecto) y sin seguir redirecciones. Guarda <n>.res («codigo destino») y <n>.body (n = linea, desde 1), para compararlas despues con
# COMPARA_GUARDADO=<carpeta> python3 compara.py <lista>, y <carpeta>/tiempos.txt con «n codigo segundos ruta». Imprime «total maximo malas» (segundos) y
# sale con 1 si alguna da 5xx o no responde.
import concurrent.futures as cf, http.client, os, sys, time
L = [l.split() for l in open(sys.argv[1]) if l.strip()]; C = sys.argv[2]; H = int(sys.argv[3]) if len(sys.argv) > 3 else 4; os.makedirs(C, exist_ok=True)
def una(n, p, r):
    t = time.perf_counter()
    try:
        c = http.client.HTTPConnection('localhost', int(p) + 1, timeout=300); c.request('GET', r); x = c.getresponse(); b = x.read(); c.close()
        cod, u = x.status, x.getheader('Location') or ''
    except Exception as e: cod, u, b = 0, '', repr(e).encode()
    t = time.perf_counter() - t
    with open(f'{C}/{n}.res', 'w') as f: f.write(f'{cod} {u}\n')
    with open(f'{C}/{n}.body', 'wb') as f: f.write(b)
    return n, cod, t, r
t0 = time.perf_counter()
with cf.ThreadPoolExecutor(H) as ex: res = sorted(ex.map(lambda a: una(*a), [(n, p, r) for n, (p, r) in enumerate(L, 1)]))
tot = time.perf_counter() - t0
with open(f'{C}/tiempos.txt', 'w') as f:
    for n, c, t, r in res: f.write(f'{n} {c} {t:.4f} {r}\n')
mal = [r for n, c, t, r in res if not 100 <= c < 500]
print(f'{tot:.3f} {max(t for _, _, t, _ in res):.3f} {len(mal)}')
sys.exit(1 if mal else 0)
