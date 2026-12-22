#!/usr/bin/env python3
# contadores.py <reinicios> <peticiones> [VAR=valor ...]: contadores de hardware por peticion de cada variante (P, E, L, como rota.py, en cuadrado latino).
# En cada reinicio, pagina y grupo de eventos, y en cada servidor (orden al azar), «perf stat» se engancha al trabajador con los eventos apagados; se
# encienden por la tuberia de control (con confirmacion) justo antes de <peticiones> peticiones seguidas y se apagan cuando el trabajador queda parado
# (cuenta tambien el trabajo despues de la respuesta; «parado» es tres lecturas iguales de su tiempo de procesador, una aproximacion).
# Cada grupo va en una tanda propia, para que perf no tenga que turnar los eventos; cada tanda se guarda con su valor, el nombre que dio perf y el
# porcentaje de tiempo que conto. Las instrucciones por ciclo (IPC) salen solo de una tanda que tenga las dos cosas.
# GRUPOS="instructions,cycles;branch-misses,L1-icache-load-misses;..."; PRUEBA=1 solo comprueba que grupos se pueden contar en esta maquina y los
# escribe en una linea «GRUPOS=...» (sale con 3 si ninguno). En WSL 2 no hay contadores de hardware.
# Sirve para ver si el sobrecoste de la extension es trabajo (mas instrucciones) o espera (las mismas instrucciones en mas ciclos).
import json, math, os, random, select, signal, statistics as st, subprocess, sys, tempfile, time
ORIG = sys.argv[:]; R, N = int(sys.argv[1]), int(sys.argv[2]); sys.argv = [sys.argv[0], '0', '0', '-'] + sys.argv[3:]
import repite as rp
import variantes as va
G = [g.split(',') for g in va.E.get('GRUPOS', 'instructions,cycles;branch-misses,L1-icache-load-misses;iTLB-load-misses,dTLB-load-misses;cache-misses,cycles').split(';')]
ENV = {**os.environ, 'LC_ALL': 'C'}   # el separador decimal de perf depende del idioma
PLAZO = int(va.E.get('PLAZO', 120))   # segundos como mucho por tanda
def pedido(x, g):   # que evento pedido es el que perf devolvio con el nombre x: el mismo, o el mismo con «:u» si perf solo pudo contar usuario
    for ev in g:
        if x == ev or (':' not in ev and x == ev + ':u'): return ev
def alcance(nombre): m = nombre.split(':', 1)[1] if ':' in nombre else ''; return 'usuario' if 'u' in m and 'k' not in m else 'todo' if not m or 'k' in m else m
def lee(texto, g):   # {evento pedido: {'valor', 'nombre', 'contado'}}; para si falta alguno o alguno no tiene cifra
    d = {}
    for l in texto.splitlines():
        x = l.split(',')
        if len(x) > 4 and (ev := pedido(x[2], g)):
            if not x[0].replace('.', '').isdigit(): raise RuntimeError(f'{x[2]} no se pudo contar: {l}')
            d[ev] = {'valor': float(x[0]), 'nombre': x[2], 'contado': float(x[4] or 0)}
    if set(d) != set(g): raise RuntimeError(f'perf no dio todos los eventos de {g}: {texto[-400:]}')
    return d
def prueba():   # que grupos se pueden contar aqui, con un programa corto
    ok = []
    for g in G:
        r = subprocess.run(['perf', 'stat', '-x,', '-e', ','.join(g), '--', 'true'], capture_output=True, text=True, env=ENV, timeout=60)
        try:
            if r.returncode: raise RuntimeError(f'perf stat sale con {r.returncode}: {r.stderr[-300:]}')
            d = lee(r.stderr, g); ok.append(g); q = ', '.join(x['nombre'] + ': ' + alcance(x['nombre']) for x in d.values())
            print(f'disponible: {",".join(g)} ({q})', flush=True)
        except RuntimeError as e: print(f'no disponible: {",".join(g)}: {e}', flush=True)
    return ok
class Plazo(Exception): pass
def alarma(*_): raise Plazo('se paso el plazo de la tanda')
signal.signal(signal.SIGALRM, alarma)
def manda(fc, fa, orden):   # escribe la orden en la tuberia de control y espera «ack» de perf
    os.write(fc, orden.encode() + b'\n'); r, _, _ = select.select([fa], [], [], 10)
    if not r or not os.read(fa, 16).startswith(b'ack'): raise RuntimeError(f'perf no confirmo «{orden}»')
def cuenta(h, pu, g, w, r):   # perf stat sobre el trabajador h durante N peticiones de la pagina r
    d = tempfile.mkdtemp(); ctl, ack, out = f'{d}/ctl', f'{d}/ack', f'{d}/out.csv'; os.mkfifo(ctl); os.mkfifo(ack); fc = fa = None
    fa = os.open(ack, os.O_RDONLY | os.O_NONBLOCK)
    p = subprocess.Popen(['perf', 'stat', '-x,', '-o', out, '-e', ','.join(g), '-D', '-1', '--control', f'fifo:{ctl},{ack}', '-p', h],
                         stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, env=ENV)
    signal.alarm(PLAZO)
    try:
        while fc is None:   # perf abre la tuberia de control al arrancar; hasta entonces no hay quien lea
            try: fc = os.open(ctl, os.O_WRONLY | os.O_NONBLOCK)
            except OSError:
                if p.poll() is not None: raise RuntimeError(f'perf termino al arrancar ({p.returncode}): {p.stderr.read().decode()[-300:]}')
                time.sleep(.01)
        time.sleep(.05); manda(fc, fa, 'enable')
        for _ in range(N):
            if w == 0: subprocess.run(rp.DB, check=True)
            rp.pide(rp.S[pu][w], r)
        rp.cpu(h); manda(fc, fa, 'disable'); p.send_signal(signal.SIGINT); p.wait(timeout=30)
        if p.returncode not in (0, -signal.SIGINT, 130): raise RuntimeError(f'perf sale con {p.returncode}: {p.stderr.read().decode()[-300:]}')
        x = lee(open(out).read(), g)
        for v in x.values(): v['valor'] /= N
        return x
    finally:
        signal.alarm(0)
        if p.poll() is None: p.kill(); p.wait()
        for f in (fc, fa):
            if f is not None: os.close(f)
        for f in (ctl, ack, out):
            if os.path.exists(f): os.remove(f)
        os.rmdir(d)
if va.E.get('PRUEBA') == '1':
    ok = prueba(); print('GRUPOS=' + ';'.join(','.join(g) for g in ok)); sys.exit(0 if ok else 3)
if len(prueba()) != len(G): sys.exit('algun grupo no se puede contar en esta maquina (PRUEBA=1 dice cuales)')
crudo = va.cabecera(); crudo['orden'] = ORIG; crudo['grupos'] = G; crudo['peticiones_por_tanda'] = N; res = []
os.makedirs('/obra/datos', exist_ok=True); ruta = va.E.get('GUARDA') or time.strftime('/obra/datos/contadores-%Y%m%d-%H%M%S.json')
for k in range(R):
    rot = va.ROT[k % len(va.ROT)]; v, e, info, H = va.arranca(rot); I = {p: va.ident(h) for p, h in H.items()}; C = {}
    for nom, w, r in rp.casos:
        C[nom] = {p: [] for p in va.PUESTOS}   # por servidor, una tanda por grupo: {'grupo', 'turno', 'eventos'}
        for i, g in enumerate(G):
            o = list(va.PUESTOS); random.shuffle(o)
            for t, pu in enumerate(o):
                x = cuenta(H[pu], pu, g, w, r); C[nom][pu].append({'grupo': i, 'turno': t, 'eventos': x})
                for ev, y in x.items():
                    if y['contado'] < 99: print(f'aviso: {y["nombre"]} solo conto el {y["contado"]:.0f} % del tiempo en {pu}', flush=True)
    assert {p: va.ident(rp.hijo(p)) for p in va.PUESTOS} == I, 'cambio algun trabajador durante la medida'
    crudo['reinicios'].append({'rotacion': rot, 'pid': I, 'info': info, 'entorno': {x: e.get(x, '') for x in va.ENTORNO}, 'cuentas': C})
    json.dump(crudo, open(ruta, 'w'))   # se guarda tras cada reinicio: si algo corta la campana, queda lo medido
    res.append((k % len(va.ROT), v, C)); print(f'reinicio {k} {rot}', flush=True)
print(f'datos: {ruta}')
nombres = {}   # el mismo alcance (usuario o todo) en todas las tandas, o no se pueden comparar
for _, _, C in res:
    for n in C:
        for pu in C[n]:
            for t in C[n][pu]:
                for ev, y in t['eventos'].items(): nombres.setdefault(ev, set()).add(y['nombre'])
for ev, s in nombres.items():
    if len(s) > 1: sys.exit(f'{ev} se conto con alcances distintos: {s}')
    if alcance(next(iter(s))) == 'usuario': print(f'aviso: {ev} solo cuenta el espacio de usuario (perf_event_paranoid); el trabajo del nucleo no esta')
base = lambda ev: ev.split(':')[0]   # instrucciones y ciclos con o sin modificadores: el IPC sale de los dos de la misma tanda, con el alcance que tengan
II = next(((i, next(e for e in g if base(e) == 'instructions'), next(e for e in g if base(e) == 'cycles')) for i, g in enumerate(G) if {'instructions', 'cycles'} <= {base(e) for e in g}), None)
EV = sorted(nombres); EV += ['IPC'] if II else []
def valor(C, nom, pu, ev):   # un evento sale de la primera tanda que lo tenga; IPC, de la tanda que tiene instrucciones y ciclos juntos
    for t in C[nom][pu]:
        if ev == 'IPC' and t['grupo'] == II[0]: return t['eventos'][II[1]]['valor'] / t['eventos'][II[2]]['valor']
        if ev in t['eventos']: return t['eventos'][ev]['valor']
def estima(a, b, ev):   # cociente a/b: media de logs por pagina y reinicio, por rotacion y luego entre rotaciones; intervalo remuestreando reinicios
    por = {}
    for rr, v, C in res:
        inv = {x: p for p, x in v.items()}; q = [(valor(C, n, inv[a], ev), valor(C, n, inv[b], ev)) for n in C]
        q = [math.log(x / y) for x, y in q if x > 0 and y > 0]   # un evento que no ocurrio (0) no da cociente
        if q: por.setdefault(rr, []).append(st.mean(q))
    if len(por) < len(va.ROT): return '-'
    m = lambda g: math.exp(st.mean(st.mean(x) for x in g.values()))
    b_ = sorted(m({rr: random.choices(x, k=len(x)) for rr, x in por.items()}) for _ in range(4000))
    return f'{m(por):.3f} [{b_[100]:.3f}-{b_[3899]:.3f}]'
if va.E.get('RECORRIDO') == '1': print('\nprueba de recorrido (RECORRIDO=1): pocos reinicios, estos intervalos no valen')
print(f"\n{'por peticion (mediana)':26}" + ''.join(f'{x:>16}' for x in va.V))
for ev in EV:
    print(f'{ev:26}' + ''.join(f"{st.median(valor(C, n, {x: p for p, x in v.items()}[x], ev) for _, v, C in res for n in C):16,.2f}" for x in va.V))
PARES = ((va.V[1], va.V[0]), (va.V[2], va.V[0]), (va.V[2], va.V[1]))
print(f"\n{'cociente':26}" + ''.join(f'{a + "/" + b:>24}' for a, b in PARES))
for ev in EV: print(f'{ev:26}' + ''.join(f'{estima(a, b, ev):>24}' for a, b in PARES))
