#!/usr/bin/env python3
# simula-varios.py <nombre=motor[,biblioteca|-]> ... : instrucciones y fallos de memoria de UNA peticion (callgrind), sin depender de la velocidad del equipo.
# Ciclos estimados = instrucciones + 10 por fallo de la cache L1 + 100 por fallo de la ultima cache + 10 por salto mal previsto. Sirve para comparar variantes; el tiempo real manda.
import os, re, subprocess, sys
PAG = [x for x in [('Drupal login', 'localhost:8601', '/user/login'), ('WordPress busqueda', 'localhost:8603', '/?s=camino')] if os.environ.get('PAGINA', '') in x[0]]
def tot(nom, fpm, lib, host, uri, n):
    m = 'nativo' if lib else 'base'; lib = '' if lib == '-' else lib   # «-»: la extension sin biblioteca
    subprocess.run(['bash', '/trabajo/pruebas/simula.sh', m, host, uri, str(n)], check=True, env={**os.environ, 'FPM': fpm, 'LIB': lib or '', 'SALIDA': nom}, stderr=subprocess.DEVNULL)
    t = open(f'/obra/cg-{nom}-{n}').read(); ev = re.search(r'^events: (.*)', t, re.M)[1].split(); v = re.findall(r'^(?:totals|summary): (.*)', t, re.M)[-1].split(); return dict(zip(ev, map(int, v + ['0'] * 9)))
for pag, host, uri in PAG:
    print(f"== {pag}\n{'':14}{'instrucciones':>14}{'fallos codigo':>15}{'fallos datos':>14}{'fallos LL':>11}{'saltos mal':>12}{'ciclos est.':>14}"); ref = None
    for a in sys.argv[1:]:
        nom, v = a.split('=', 1); fpm, _, lib = v.partition(','); x, y = tot(nom, fpm, lib, host, uri, 1), tot(nom, fpm, lib, host, uri, 5); d = {k: (y[k] - x[k]) / 4 for k in y}
        c = d['Ir'] + 10 * (d['I1mr'] + d['D1mr'] + d['D1mw'] + d['Bcm'] + d['Bim']) + 100 * (d['ILmr'] + d['DLmr'] + d['DLmw']); ref = ref or (d['Ir'], c)
        print(f"{nom:14}{d['Ir']:14,.0f}{d['I1mr']:15,.0f}{d['D1mr'] + d['D1mw']:14,.0f}{d['ILmr'] + d['DLmr'] + d['DLmw']:11,.0f}{d['Bcm'] + d['Bim']:12,.0f}{c:14,.0f}   {d['Ir'] / ref[0]:.3f} / {c / ref[1]:.3f}", flush=True)
