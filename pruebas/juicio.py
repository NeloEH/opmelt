#!/usr/bin/env python3
# juicio.py <biblioteca.so> [pid]: con el servidor nativo abierto y la biblioteca de --solo-bucles cargada, cuantos bucles hay en estudio, en nativo y retirados (lee la memoria compartida del juicio).
# «sin estrenar» incluye el relleno de la seccion.
import collections, struct, sys
lib = sys.argv[1]; pid = sys.argv[2] if len(sys.argv) > 2 else open('/run/nativo.pid').read().strip()
m = [l.split() for l in open(f'/proc/{pid}/maps')]; n = [i for i, l in enumerate(m) if l[-1].endswith(lib)]
z = [l for l in m[n[0]:n[-1] + 4] if l[1] == 'rw-s']; assert len(z) == 1, z
a, b = (int(x, 16) for x in z[0][0].split('-')); f = open(f'/proc/{pid}/mem', 'rb'); f.seek(a); d = f.read(b - a - 4096)
c = collections.Counter(('sin estrenar' if not s else 'en estudio', 'en nativo', 'retirado')[min(v, 2)] for v, s in struct.iter_unpack('<Ii', d))
print(dict(c))
