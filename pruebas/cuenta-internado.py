#!/usr/bin/env python3
# cuenta-internado.py [vueltas, 10]: con NATIVO_CUENTA_INTERNADO=1 en el servidor nativo (sin biblioteca, 1 trabajador), cuanto trabajo hace por pagina la busqueda
# de claves internadas de unserialize() en regimen estable (los dos sitios usan el mismo trabajador: la cuenta se lee siempre en Drupal), y cuanto se ahorraria con una cache pequena. Se calienta antes; cuenta solo las vueltas medidas.
import http.client, json, subprocess, sys
N = int(sys.argv[1]) if len(sys.argv) > 1 else 10
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
casos = [('Drupal portada', 8602, '/'), ('Drupal login', 8602, '/user/login'), ('WordPress portada', 8604, '/'), ('WordPress busqueda', 8604, '/?s=camino')]
def pide(p, r): c = http.client.HTTPConnection('localhost', p, timeout=100); c.request('GET', r, headers={'Host': f'localhost:{p}'}); x = c.getresponse(); b = x.read(); assert x.status == 200, (p, r, x.status); return b
def info(p): i = json.loads(pide(8602, '/_info.php').decode().rsplit('}[', 1)[0] + '}'); return i['internado']
def resta(a, b):
    if isinstance(a, dict): return {k: resta(a[k], b[k]) for k in a}
    return a - b
print(f"{'por peticion':20}{'llamadas':>9}{'KB':>7}{'encontr.':>9}{'Mciclos':>9}  cache por proceso 64/256/1024: aciertos y Mciclos ahorrables  |  por peticion 1024")
for nom, p, r in casos:
    for _ in range(5): (p == 8602 and subprocess.run(DB, check=True)), pide(p, r)
    a = info(p)
    for _ in range(N):
        if p == 8602: subprocess.run(DB, check=True)
        pide(p, r)
    d = resta(info(p), a); f = lambda x: x / N
    pr = '  '.join(f"{f(d['proceso'][k]['aciertos']):6.0f} {f(d['proceso'][k]['ciclos']) / 1e6:5.2f}" for k in ('64', '256', '1024'))
    print(f"{nom:20}{f(d['llamadas']):9.0f}{f(d['bytes']) / 1024:7.1f}{f(d['encontradas']):9.0f}{f(d['ciclos']) / 1e6:9.2f}  {pr}  |  {f(d['peticion']['1024']['aciertos']):6.0f} {f(d['peticion']['1024']['ciclos']) / 1e6:5.2f}"
          f"   largo: " + ' '.join(f"{k}:{f(v):.0f}" for k, v in d['largo'].items()))
    # ahorro neto de la cache por peticion de 1024: lo que costaron en opcache las llamadas que acertaria, menos mirar la cache en todas (mismo reloj en los dos)
    print(f"{'':20}mirar la cache: {f(d['ciclos_busqueda']) / 1e6:.2f} Mciclos; ahorro neto {(d['peticion']['1024']['ciclos'] - d['ciclos_busqueda']) / N / 1e6:.2f} Mciclos por peticion")
