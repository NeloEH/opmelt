#!/usr/bin/env python3
# arranque.py <reinicios> [VAR=valor ...]: coste de arrancar en frio. Tras cada reinicio (OPcache vacio), CPU de todo el servidor hasta servir una vez las 4 paginas:
# el proceso que arranca php-fpm (inicia los modulos y se va al pasar a segundo plano; lo mide sirve.sh con MIDE_ARRANQUE) + maestro + trabajadores,
# contado cuando todos estan parados (Drupal sigue trabajando despues de enviar la pagina). Y el tiempo de la primera peticion de cada pagina.
# Sin biblioteca, salvo BIB=<nombre> (/obra/<nombre>.so en el servidor nativo: incluye cargarla y enlazar en la primera peticion).
import json, os, random, statistics as st, subprocess, sys, time
R = int(sys.argv[1]); A = sys.argv[2:]; BIB = next((x[4:] for x in A if x.startswith('BIB=')), '-')
sys.argv = [sys.argv[0], '0', '0', BIB] + [x for x in A if not x.startswith('BIB=')]
import repite as rp
rp.env['MIDE_ARRANQUE'] = '1'
def grupo(n): m = open(f'/run/{rp.PID[n]}.pid').read().strip(); return [m] + open(f'/proc/{m}/task/{m}/children').read().split()
def parado(n, g):   # CPU del grupo cuando lleva 3 lecturas seguidas sin moverse; para si cambia algun proceso o pasan 10 s
    a = None; q = 0; t = time.time()
    while q < 3:
        if time.time() - t > 10: sys.exit(f'{n}: no queda parado en 10 s')
        if grupo(n) != g: sys.exit(f'{n}: cambiaron los procesos durante la medida')
        b = sum(rp.lee(p) for p in g); q = q + 1 if b == a else 0; a = b; time.sleep(.01)
    return a
res = {n: {'arranque': [], 'cpu': [], **{nom: [] for nom, _, _ in rp.casos}} for n in rp.S}
for k in range(R):
    for n in rp.S:
        try: os.remove(f'/run/arranque-{rp.PID[n]}.ms')
        except FileNotFoundError: pass
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=rp.env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); time.sleep(1)
    subprocess.run(rp.DB, check=True); o = list(rp.S); random.shuffle(o)
    for n in o:
        g = grupo(n); ini = float(open(f'/run/arranque-{rp.PID[n]}.ms').read())
        for nom, w, r in rp.casos:
            if w == 0: subprocess.run(rp.DB, check=True)
            t = time.perf_counter(); rp.pide(rp.S[n][w], r); res[n][nom].append(1000 * (time.perf_counter() - t))
        res[n]['arranque'].append(ini); res[n]['cpu'].append(ini + parado(n, g))
    rp.comprueba(k)   # despues de medir los tres: la biblioteca cargada de verdad (con BIB=) o ninguna
os.makedirs('/obra/datos', exist_ok=True); ruta = rp.E.get('GUARDA') or time.strftime('/obra/datos/arranque-%Y%m%d-%H%M%S.json')
json.dump({'orden': sys.argv, 'variables': rp.E, 'lib': rp.env['LIB'], 'res': res, 'info': [r['info'] for r in rp.crudo['reinicios']]}, open(ruta, 'w')); print(f'datos de cada reinicio: {ruta}')
print(f"{'medianas, ms':16}{'proceso de arranque':>21}{'CPU total':>11}" + ''.join(f'{nom:>20}' for nom, _, _ in rp.casos))
for n in rp.S: print(f'{n:16}{st.median(res[n]["arranque"]):21.0f}{st.median(res[n]["cpu"]):11.0f}' + ''.join(f'{st.median(res[n][nom]):20.0f}' for nom, _, _ in rp.casos))
