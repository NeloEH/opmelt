#!/usr/bin/env python3
# variantes.py: lo comun a rota.py y contadores.py. Que es cada variante, como se reparte entre los tres servidores y como se comprueba.
# Se importa despues de repite.py (usa su entorno, sus puertos y sus funciones).
import json, os, subprocess, time
import repite as rp
E = rp.E; LIB = E.get('LIB', '/obra/sel68g.so'); LIB2 = E.get('LIB2', ''); CAL = E.get('CALIBRA') == '1'; EXTSO = '/obra/ext/modules/opmelt.so'
OPC = '-d opcache.jit=disable'; EXT = f'{OPC} -d zend_extension={EXTSO}'
pag4k = lambda i: i['paginas'] in ('texto=4k opcache=normal', 'texto=4k opcache=alineada')   # paginas de 4 KB; «alineada»: opcache cayo por azar en una direccion multiplo de 2 MB (sin paginas de 2 MB)
es_e = lambda i: i is not None and not i['funciones_en_biblioteca'] and not i['enlazadas'] and pag4k(i)
# nombre: (opciones de PHP, variables, comprobacion de nativo_info() en ese servidor)
DEF = {'P': (OPC, '', lambda i: i is None),
       'Po': (OPC, 'OPMELT_CLASSMAP=opt', lambda i: i is None),   # Po y Ps: PHP oficial con el autoloader de Drupal optimizado y con el de siempre (pruebas/autoload-variantes.sh pon)
       'Ps': (OPC, 'OPMELT_CLASSMAP=sin', lambda i: i is None),
       'E': (EXT, '', lambda i: es_e(i) and i['marcador'] == 'compartido' and i['aviso_por_peticion'] and 'cache_llamadas' not in i and 'detector' not in i),
       'K': (EXT, 'NATIVO_LLAMADAS=1', lambda i: es_e(i) and i['marcador'] == 'compartido' and 'cache_llamadas' in i),   # K: E con la cache de llamadas por nombre (opmelt.llamadas)
       'Em': (EXT, 'NATIVO_MARCADOR=si_hace_falta', lambda i: es_e(i) and i['marcador'] == 'del_proceso' and i['aviso_por_peticion']),
       'Ea': (EXT, 'NATIVO_ACTIVA=si_hace_falta', lambda i: es_e(i) and i['marcador'] == 'compartido' and not i['aviso_por_peticion']),
       'L': (EXT, f'NATIVO_LIB={LIB}', lambda i: i is not None and i.get('biblioteca') == LIB and i['enlazadas'] > 0 and pag4k(i)),
       'C': (EXT, f'NATIVO_LIB={LIB} NATIVO_ENLAZA=no', lambda i: i is not None and i.get('biblioteca') == LIB and i['enlazadas'] == 0 and i.get('encontradas_sin_enlazar', 0) > 0 and pag4k(i)),   # C: L cargada sin enlazar (diagnostico)
       'M': (EXT, f'NATIVO_LIB={LIB2}', lambda i: i is not None and i.get('biblioteca') == LIB2 and i['enlazadas'] > 0 and pag4k(i))}   # M: otra biblioteca (LIB2=), para comparar dos
MOTOR = E.get('MOTOR_FPM', '/obra/motor/fpm-rapido')   # el motor ajustado de docker/motor.sh (PGO y LTO), para Pm
DEF['Pm'] = (OPC, '', lambda i: i is None)   # Pm: PHP 8.5.13 ajustado, sin la extension
DEF['Eg'] = (f'{EXT} -d opmelt.paginas=2m', '', lambda i: i is not None and i['paginas'] == 'texto=2m opcache=2m' and i['texto_php_bytes_en_2m'] > 0 and DEF['E'][2]({**i, 'paginas': 'texto=4k opcache=normal'}))   # Eg: PHP oficial con la extension y paginas de 2 MB
DEF['D'] = (f'{EXT} -d opmelt.detecta=/obra/detecta/rota.tsv -d opmelt.detecta_mb=4000', '', lambda i: es_e(i) and i.get('detector') is True)   # D: E con el detector encendido (ext/detecta.c), con sitio de sobra para que no se pare
DEF['Et'] = (f'{EXT} -d opmelt.paginas=texto', '', lambda i: i is not None and i['paginas'] in ('texto=2m opcache=normal', 'texto=2m opcache=alineada') and i['texto_php_bytes_en_2m'] > 0 and DEF['E'][2]({**i, 'paginas': 'texto=4k opcache=normal'}))   # Et: como Eg, solo el codigo de PHP en paginas de 2 MB
DEF['Eo'] = (f'{EXT} -d opmelt.paginas=opcache', '', lambda i: i is not None and i['paginas'] == 'texto=4k opcache=2m' and i['opcache_bytes_en_2m'] > 0 and DEF['E'][2]({**i, 'paginas': 'texto=4k opcache=normal'}))   # Eo: como Eg, solo la memoria de opcache en paginas de 2 MB
FPM = {'Pm': MOTOR}   # el binario de PHP-FPM de cada variante; las demas, el oficial
V = E.get('VARIANTES', 'P E L').split(); MAPA = 'Po' in V or 'Ps' in V; assert all(x in DEF for x in V) and (CAL or len(V) == 3), V
ROT = [(V[0],) * 3] if CAL else [(V[0], V[1], V[2]), (V[2], V[0], V[1]), (V[1], V[2], V[0])]
PUESTOS = ('base', 'control', 'nativo'); DRUPAL = {'base': 8601, 'control': 8605, 'nativo': 8602}
def entorno(rot):
    v = dict(zip(PUESTOS, rot)); e = {**rp.env}
    e['BASE_EXTRA'], e['ENV_BASE'] = DEF[v['base']][0], DEF[v['base']][1]
    e['JIT_OPC'], e['ENV_JIT'] = DEF[v['control']][0], DEF[v['control']][1]
    e['NATIVO_OPC'] = DEF[v['nativo']][0]; e['ENV_NATIVO'] = ' '.join(x for x in DEF[v['nativo']][1].split() if not x.startswith('NATIVO_LIB='))   # la biblioteca del puesto nativo va por LIB
    e['LIB'] = {'L': LIB, 'C': LIB, 'M': LIB2}.get(v['nativo'], '')
    e['FPM_BASE'], e['FPM_JIT'], e['FPM_NATIVO'] = (FPM.get(v[p], 'php-fpm') for p in PUESTOS)
    return v, e
def arranca(rot):   # (re)arranca los tres servidores con la rotacion, calienta y comprueba; devuelve variantes, entorno, info y trabajadores
    v, e = entorno(rot)
    subprocess.run(['bash', '/trabajo/docker/sirve.sh', 'nativo'], env=e, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL, check=True); time.sleep(1)
    for nom, w, r in rp.casos:
        for p in PUESTOS:
            for _ in range(int(E.get('CALIENTA', 5))): rp.pide(rp.S[p][w], r)
    info = comprueba(v); H = {p: rp.hijo(p) for p in PUESTOS}
    return v, e, info, H
def comprueba(v):   # cada servidor tiene la variante que le toca; devuelve lo que dijo cada uno
    r = {}
    for p, x in v.items():
        c = rp.http.client.HTTPConnection('localhost', DRUPAL[p], timeout=100); c.request('GET', '/_info.php'); s = c.getresponse().read().decode()
        i = None if s.startswith('null') else json.loads(s.rsplit('}[', 1)[0] + '}')
        assert DEF[x][2](i), (p, x, 'no es la variante pedida', i); r[p] = i
        pid = open('/run/' + {'base': 'base', 'control': 'jit', 'nativo': 'nativo'}[p] + '.pid').read().strip(); exe = os.path.realpath('/proc/' + pid + '/exe')   # el motor que corre de verdad
        assert exe == os.path.realpath(FPM[x] if x in FPM else subprocess.run(['sh', '-c', 'command -v php-fpm'], capture_output=True, text=True).stdout.strip()), (p, x, 'motor equivocado', exe)
        if MAPA:   # que autoloader carga de verdad cada servidor: Po el optimizado, Ps el de siempre; los demas, el del sitio (se apunta)
            c = rp.http.client.HTTPConnection('localhost', DRUPAL[p], timeout=100); c.request('GET', '/_clases.php'); m = json.loads(c.getresponse().read().decode())['mapa']
            assert x not in ('Po', 'Ps') or (m > 1000) == (x == 'Po'), (p, x, 'autoloader equivocado', m); r[p] = (i or {}) | {'mapa': m}
    return r
def ident(p): return [p, open(f'/proc/{p}/stat').read().rsplit(')', 1)[1].split()[19]]   # PID y momento de arranque
def archivo(f): s = os.stat(f); return [f, s.st_size, int(s.st_mtime)]
ENTORNO = ('BASE_EXTRA', 'ENV_BASE', 'JIT_OPC', 'ENV_JIT', 'NATIVO_OPC', 'ENV_NATIVO', 'LIB', 'FIJO', 'HIJOS', 'FPM_BASE', 'FPM_JIT', 'FPM_NATIVO')
def cabecera(): return {'orden': rp.sys.argv, 'variables': E, 'variantes': V, 'rotaciones': ROT, 'inicio': time.strftime('%Y-%m-%d %H:%M:%S'), 'afinidad': rp.AFINIDAD,
                        'archivos': [archivo(f) for f in (EXTSO, LIB, LIB2, '/trabajo/docker/sirve.sh', MOTOR) if f and os.path.exists(f)], 'reinicios': []}
