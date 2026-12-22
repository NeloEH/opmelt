#!/usr/bin/env python3
# verifica-paginas.py <pid> [MB de opcache, 512]: que esta de verdad en paginas de 2 MB en un proceso de PHP-FPM, leido de /proc/<pid>/smaps (no de lo que dice la extension).
# Texto de PHP: los trozos ejecutables dentro de la imagen del ejecutable del proceso, o ya remapeados sin nombre. La imagen se reconoce por el dispositivo e inodo
# del mapeo con la ruta de /proc/<pid>/exe (en Docker, stat() da el dispositivo de la capa superpuesta y smaps el real), que debe tener el inodo de stat().
# OPcache: el unico mapeo compartido de exactamente opcache.memory_consumption; si no hay uno solo, se para.
import os, sys
pid = sys.argv[1]; mb_oc = int(sys.argv[2]) if len(sys.argv) > 2 else 512
exe = os.readlink(f'/proc/{pid}/exe'); ino = os.stat(f'/proc/{pid}/exe').st_ino
regiones = []; cur = None
for l in open(f'/proc/{pid}/smaps'):
    x = l.split()
    if '-' in x[0] and len(x) >= 5 and len(x[1]) == 4:
        a, b = (int(y, 16) for y in x[0].split('-'))
        cur = {'a': a, 'b': b, 'perm': x[1], 'dev': x[3], 'ino': int(x[4]), 'ruta': x[5] if len(x) > 5 else ''}; regiones.append(cur)
    elif x[0].endswith(':') and len(x) >= 2 and x[1].isdigit(): cur[x[0][:-1]] = int(x[1])
ids = {(r['dev'], r['ino']) for r in regiones if r['ruta'] == exe}
if len(ids) != 1 or next(iter(ids))[1] != ino: sys.exit(f'{pid}: no se reconoce la imagen de {exe} (mapeos {ids}, inodo {ino})')
img = [r for r in regiones if (r['dev'], r['ino']) in ids]
ini, fin = min(r['a'] for r in img), max(r['b'] for r in img)
texto = [r for r in regiones if ini <= r['a'] < fin and 'x' in r['perm'] and (r in img or r['ino'] == 0)]
oc = [r for r in regiones if r['perm'][3] == 's' and r['b'] - r['a'] == mb_oc << 20]
if len(oc) != 1: sys.exit(f'{pid}: {len(oc)} mapeos compartidos de {mb_oc} MB; no se sabe cual es opcache')
oc = oc[0]; mb = lambda v: v / 1024
t = sum(r['b'] - r['a'] for r in texto) >> 20; th = sum(r.get('AnonHugePages', 0) + r.get('FilePmdMapped', 0) for r in texto)
print(f"texto PHP {t} MB, en 2 MB {mb(th):.0f} MB ({'remapeado' if any(r['ino'] == 0 for r in texto) else 'del archivo'})  |  "
      f"opcache {mb_oc} MB en {oc['a']:#x} ({'alineada' if oc['a'] % (2 << 20) == 0 else 'sin alinear'}), en memoria {mb(oc.get('Rss', 0)):.0f} MB, en 2 MB {mb(oc.get('ShmemPmdMapped', 0)):.0f} MB")
