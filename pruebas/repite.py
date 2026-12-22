#!/usr/bin/env python3
# Medicion que separa el ruido: reinicia los servidores R veces, porque cada proceso queda colocado en memoria de otra forma y eso cambia su velocidad.
# repite.py <reinicios> <vueltas> <biblioteca|-> [VAR=valor ...]   (variables para sirve.sh: FPM_JIT, FPM_NATIVO, JIT_OPC, BASE_EXTRA...)
# La columna «control» es el servidor 8605/8606: PHP normal otra vez salvo que se indique otra cosa en JIT_OPC o FPM_JIT.
import atexit, http.client, json, os, random, statistics as st, subprocess, sys, time
R, N, L = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]; E = dict(x.split('=', 1) for x in sys.argv[4:])
# Afinidad segun la maquina: PHP en un nucleo (FIJO), nginx en otros y este cliente en los ultimos, sin compartirlos. Con 12 o mas procesadores,
# como en el equipo donde se midio todo: PHP en el tercero (el 2 alli), nginx en los cuatro siguientes al cuarto y el cliente en los cuatro de despues,
# siempre entre los procesadores permitidos. Con 3 a 11: PHP en el primero, el cliente en el ultimo tercio y nginx en el resto. Con 1 o 2: PHP en el
# primero y nginx y el cliente en todos (comparten procesador con PHP: la medida es peor). FIJO= elige otro para PHP, si esta permitido.
_cpus = sorted(os.sched_getaffinity(0))
if len(_cpus) >= 12: _fijo, _ngx, _cli = _cpus[2], _cpus[4:8], _cpus[8:12]
elif len(_cpus) >= 3: _fijo = _cpus[0]; _k = max(1, len(_cpus) // 3); _cli = _cpus[-_k:]; _ngx = [c for c in _cpus[1:] if c not in _cli] or _cli
else: _fijo, _ngx, _cli = _cpus[0], _cpus, _cpus
env = {**os.environ, 'FIJO': str(_fijo), 'JIT_OPC': '-d opcache.jit=disable', **E, 'HIJOS': '1'}
assert int(env['FIJO']) in _cpus, f"FIJO={env['FIJO']} no esta entre los procesadores permitidos {_cpus}"
AFINIDAD = {'procesadores': _cpus, 'php': env['FIJO'], 'nginx': _ngx, 'cliente': _cli}
env['LIB'] = '' if L == '-' else f'/obra/{L}.so'
DB = ['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;']
casos = [('Drupal portada', 0, '/'), ('Drupal login', 0, '/user/login'), ('WordPress portada', 1, '/'), ('WordPress busqueda', 1, '/?s=camino')]
if E.get('CASOS'): casos = [(x, int(x[0] == 'W'), x[1:]) for x in E['CASOS'].split()]   # CASOS='D/user/password W/?p=3': otras paginas (D, Drupal; W, WordPress)
S = {'base': (8601, 8603), 'control': (8605, 8606), 'nativo': (8602, 8604)}; PID = {'base': 'base', 'control': 'jit', 'nativo': 'nativo'}
def pide(p, r): c = http.client.HTTPConnection('localhost', p, timeout=100); c.request('GET', r, headers={'Host': f'localhost:{p}'}); x = c.getresponse(); x.read(); assert x.status == 200, (p, r, x.status)
def comprueba(k):   # en cada reinicio: el servidor «nativo» tiene cargada la biblioteca pedida (ruta, fecha y tamano) con funciones enlazadas, o ninguna. Que se ejecuten se mide aparte, con --cuenta.
    c = http.client.HTTPConnection('localhost', 8602, timeout=100); c.request('GET', '/_info.php'); i = json.loads(c.getresponse().read().decode().rsplit('}[', 1)[0] + '}')
    if env['LIB']:
        f = os.stat(env['LIB'])   # la misma biblioteca que se pidio, y la version recien compilada (no la de un servidor anterior)
        assert i['activo'] and i['funciones_en_biblioteca'] > 0 and i['enlazadas'] > 0, ('la biblioteca no esta activa', i)
        assert (i.get('biblioteca'), i.get('biblioteca_fecha'), i.get('biblioteca_bytes')) == (env['LIB'], int(f.st_mtime), f.st_size), ('otra biblioteca', i)
    else: assert not i['funciones_en_biblioteca'] and not i['enlazadas'], ('hay codigo nativo sin pedirlo', i)
    crudo['reinicios'].append({'info': i, 'casos': {}})
    if k == 0: print(f"comprobado: {env['LIB'] or 'sin biblioteca'}, {i['funciones_en_biblioteca']} funciones en la biblioteca, {i['enlazadas']} enlazadas tras calentar", flush=True)
def hijo(n): p = open(f'/run/{PID[n]}.pid').read().strip(); return open(f'/proc/{p}/task/{p}/children').read().split()[0]
def lee(h): return int(open(f'/proc/{h}/schedstat').read().split()[0]) / 1e6
def cpu(h):   # Drupal sigue trabajando despues de enviar la pagina: se espera a que el proceso quede parado, para contar tambien ese trabajo
    a = lee(h); q = 0
    while q < 3: time.sleep(.004); b = lee(h); q = q + 1 if b == a else 0; a = b
    return a
res = {c[0]: [] for c in casos}
# Cada medida, no solo el resumen: CPU en ms de cada peticion, por reinicio, pagina y servidor, con la orden y las variables. GUARDA=ruta; por defecto en /obra/datos.
crudo = {'orden': sys.argv, 'variables': E, 'lib': env['LIB'], 'afinidad': AFINIDAD, 'inicio': time.strftime('%Y-%m-%d %H:%M:%S'), 'reinicios': [],
         'entorno': {k: v for k, v in env.items() if k in ('JIT_OPC', 'ENV_BASE', 'ENV_JIT', 'ENV_NATIVO', 'BASE_EXTRA', 'NATIVO_EXTRA', 'FPM_BASE', 'FPM_JIT', 'FPM_NATIVO', 'LIB', 'HIJOS', 'FIJO', 'MOTOR')}}
os.sched_setaffinity(0, set(_cli))
# Un bucle vacio de prioridad minima impide que el nucleo se duerma o baje de frecuencia entre peticiones; PHP lo desplaza en cuanto tiene trabajo.
vela = subprocess.Popen(['taskset', '-c', env['FIJO'], 'chrt', '-i', '0', 'bash', '-c', 'while :; do :; done']); atexit.register(vela.kill)
for x in subprocess.run(['pgrep', 'nginx'], capture_output=True, text=True).stdout.split(): subprocess.run(['taskset', '-cp', ','.join(map(str, _ngx)), x], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
if __name__ == '__main__':   # importado (perfil-cpu.py) solo prepara el entorno y las funciones
    for k in range(R):
        subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); subprocess.run(['sleep', '1'])
        for n in S:
            for nom, w, r in casos:
                for _ in range(int(E.get('CALIENTA', 3))): pide(S[n][w], r)   # CALIENTA=10 con JIT: compila sus trazas en las 5 primeras
        comprueba(k); H = {n: hijo(n) for n in S}; crudo['reinicios'][-1]['pid'] = H; crudo['reinicios'][-1]['orden'] = {}
        for nom, w, r in casos:
            T = {n: [] for n in S}; crudo['reinicios'][-1]['orden'][nom] = []
            for i in range(N):
                o = list(S); random.shuffle(o); crudo['reinicios'][-1]['orden'][nom].append(o)
                for n in o:
                    if w == 0: subprocess.run(DB, check=True)
                    a = cpu(H[n]); pide(S[n][w], r); T[n].append(cpu(H[n]) - a)
            # Cociente vuelta a vuelta: las tres peticiones van seguidas y comparten la frecuencia que tenga el procesador en ese momento.
            crudo['reinicios'][-1]['casos'][nom] = T
            assert {n: hijo(n) for n in S} == H, 'cambio algun trabajador durante la medida'
            q = lambda a, b: st.median(x / y for x, y in zip(T[a], T[b])); res[nom].append((st.median(T['base']), q('control', 'base'), q('nativo', 'base'), q('nativo', 'control')))
    os.makedirs('/obra/datos', exist_ok=True); g_ruta = E.get('GUARDA') or time.strftime('/obra/datos/repite-%Y%m%d-%H%M%S.json')
    with open(g_ruta, 'w') as f: json.dump(crudo, f)
    print(f'datos de cada peticion: {g_ruta}', flush=True)
    def ic(v):   # mediana e intervalo del 95 % por remuestreo
        b = sorted(st.median(random.choices(v, k=len(v))) for _ in range(4000)); return f'{st.median(v):.3f} [{b[100]:.3f}-{b[3899]:.3f}]'
    print(f"{'':20}{'PHP ms':>8}{'control/PHP':>24}{'nativo/PHP':>24}{'nativo/control':>24}")
    G = {'c': [], 'n': [], 'nc': []}
    for nom, v in res.items():
        _, c, n, nc = zip(*v)
        G['c'].append(c); G['n'].append(n); G['nc'].append(nc); print(f"{nom:20}{st.median(x[0] for x in v):8.1f}{ic(c):>24}{ic(n):>24}{ic(nc):>24}", flush=True)
    g = {k: [st.geometric_mean(x) for x in zip(*v)] for k, v in G.items()}; print(f"{'MEDIA':28}{ic(g['c']):>24}{ic(g['n']):>24}{ic(g['nc']):>24}")
