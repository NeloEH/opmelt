#!/usr/bin/env python3
# bucles.py <muestras> [--top N] [--json salida.json] [--min 2000]: lee el archivo de opmelt.muestrea y dice, por ruta, cuanto tiempo de CPU pasa dentro de cada bucle PHP.
# Los PC se resuelven con la tabla de simbolos completa (nm) del binario que los produjo: hay que correrlo en la misma maquina, con un PHP sin quitar simbolos.
# Clases: «vm» (PC en la maquina virtual: execute_ex, ZEND_*_HANDLER, *_SPEC*), «auxiliar» (PC en otra funcion del motor con una funcion de usuario arriba:
# busquedas, asignacion... de esa instruccion), «interna» (arriba una funcion interna de PHP), «sin_php» (fuera de PHP), «tras_peticion» (despues de RSHUTDOWN).
# A(L, ruta) = muestras «vm» o «auxiliar» cuya instruccion de usuario de arriba cae dentro del bucle L (salto hacia atras [destino, salto]), entre todas las de la ruta.
# Criterio fijado antes de medir: candidato a explorar si A >= 2,0 % en una ruta con >= --min muestras y el extremo
# inferior del intervalo al 95 % por remuestreo de peticiones >= 1,5 %. Los tipos (por instruccion, solo muestras exactas en la VM) se informan, no descartan.
import bisect, collections, json, random, re, subprocess, sys

args = sys.argv[1:]; top = 10; sal = None; minimo = 2000
for op in ('--top', '--json', '--min'):
    if op in args:
        i = args.index(op); v = args[i + 1]; del args[i:i + 2]
        if op == '--top': top = int(v)
        elif op == '--json': sal = v
        else: minimo = int(v)

tablas = {}
def simbolo(obj, off):
    if obj not in tablas:
        t = []
        for opc in (['nm', '-n', '-S', '--defined-only'], ['nm', '-n', '-S', '-D', '--defined-only']):
            try: s = subprocess.run(opc + [obj], capture_output=True, text=True).stdout
            except Exception: s = ''
            # con -S: direccion, tamano, tipo, nombre; el PC tiene que caer dentro de la funcion, no solo despues de su inicio
            t = [(int(x[0], 16), int(x[1], 16), x[3]) for x in (l.split(None, 3) for l in s.splitlines()) if len(x) == 4 and x[2].lower() in 'tw']
            if t: break
        t.sort(); tablas[obj] = ([a for a, _, _ in t], t)
    a, t = tablas[obj]; i = bisect.bisect_right(a, off) - 1
    return t[i][2] if i >= 0 and off < t[i][0] + max(t[i][1], 1) else '?'
VM = re.compile(r'^(execute_ex|ZEND_\w+_HANDLER|\w*_SPEC\w*|zend_vm_\w+)(\.\w+)*$')

def sitio_de(pila):
    return next(('wp' if 'wp' in x else 'drupal' for x in ('/sitio/wp/', '/sitio/drupal/') if x in pila), None)
# Primera pasada (archivos sin puerto, de versiones anteriores): el sitio de cada peticion sale de las rutas de sus pilas; las muestras sin pila y las
# de tras la peticion (linea T, que precede a la peticion siguiente del mismo proceso) se asignan a su peticion.
sitio_pet = {}
for linea in open(args[0], encoding='utf-8', errors='replace'):
    if linea.startswith('M\t'):
        c = linea.split('\t', 10)
        if c[2] not in sitio_pet:
            x = sitio_de(c[9])
            if x: sitio_pet[c[2]] = x
bucles = {}; tarde = None
rutas = collections.defaultdict(lambda: {'n': 0, 'clase': collections.Counter(), 'exactas': 0, 'perdidas': 0, 'sym': collections.Counter(),
                                         'pet': collections.defaultdict(collections.Counter), 'tipos': collections.defaultdict(collections.Counter),
                                         'incl': collections.Counter(), 'interna': collections.Counter(), 'propia': collections.Counter(), 'recursiva': 0, 'no_cache': 0, 'sin_tabla': 0, 'discrepa': 0})
for linea in open(args[0], encoding='utf-8', errors='replace'):
    c = linea.rstrip('\n').split('\t')
    if c[0] == 'B':
        bucles[c[1]] = sorted({tuple(map(int, x.split('-'))) for x in c[2].split(',') if x})
    elif c[0] == 'P':
        rutas[c[1]]['perdidas'] += int(c[2])
    elif c[0] == 'T':
        tarde = (c[1], int(c[2]))
    elif c[0] == 'M':
        uri, pet, clase, obj, off, exacta, t1, t2, pila = c[1], c[2], int(c[3]), c[4], int(c[5], 16), int(c[6]), int(c[7]), int(c[8]), c[9]
        marcos = [(f, int(i)) for f, i in (m.rsplit('@', 1) for m in pila.split('|'))] if pila else []
        if tarde:
            pid, seq = pet.split('.'); ant = f'{pid}.{int(seq) - 1}'; u = tarde[0]
            if not re.match(r'\d+ ', u) and ant in sitio_pet: u = sitio_pet[ant] + ' ' + u
            rt = rutas[u]; rt['n'] += tarde[1]; rt['clase']['tras_peticion'] += tarde[1]; rt['pet'][ant]['_n'] += tarde[1]; tarde = None
        if not re.match(r'\d+ ', uri) and pet in sitio_pet: uri = sitio_pet[pet] + ' ' + uri
        r = rutas[uri]; r['n'] += 1; p = r['pet'][pet]; p['_n'] += 1
        sym = simbolo(obj, off)
        k = 'sin_php' if clase == 2 or not marcos else 'interna' if clase == 1 else 'vm' if VM.match(sym) else 'auxiliar'
        exacta = exacta and k == 'vm'
        if k != 'vm' and len(c) > 10 and marcos and int(c[10]) >= 0:
            # fuera de la VM, r15 puede no ser la instruccion en curso: se usa la que Zend guardo en el marco
            if int(c[10]) != marcos[0][1]: r['discrepa'] += 1
            marcos[0] = (marcos[0][0], int(c[10]))
        r['clase'][k] += 1; r['exactas'] += exacta
        if k == 'auxiliar': r['sym'][sym] += 1
        if marcos and marcos[0][0] == 'no_cache': r['no_cache'] += 1
        nombres = [f for f, _ in marcos if f not in ('no_cache', 'tabla_llena')]
        if len(nombres) != len(set(nombres)): r['recursiva'] += 1
        if marcos and k in ('vm', 'auxiliar'): r['propia'][marcos[0][0]] += 1
        if marcos and marcos[0][0] not in bucles and marcos[0][0] not in ('no_cache', 'tabla_llena'): r['sin_tabla'] += 1
        vistos = set()
        for j, (f, i) in enumerate(marcos):
            for (a, b) in bucles.get(f, []):
                if a <= i <= b and (f, a, b) not in vistos:
                    vistos.add((f, a, b)); r['incl'][(f, a, b)] += 1
                    if j == 0 and k in ('vm', 'auxiliar'):
                        p[(f, a, b)] += 1
                        if exacta: r['tipos'][(f, a, b)][(i, t1, t2)] += 1
                    if j == 0 and k == 'interna': r['interna'][(f, a, b)] += 1
        if marcos and k in ('vm', 'auxiliar') and any(a <= marcos[0][1] <= b for a, b in bucles.get(marcos[0][0], [])): p['_bucle'] += 1

def intervalo(r, clave, B=1000):
    # remuestreo de peticiones completas: las muestras de una peticion no son independientes
    ps = [(x.get(clave, 0), x['_n']) for x in r['pet'].values()]
    if len(ps) < 2: return None, None
    rnd = random.Random(1); v = []
    for _ in range(B):
        k = n = 0
        for _ in range(len(ps)): a, b = ps[rnd.randrange(len(ps))]; k += a; n += b
        v.append(k / n if n else 0)
    v.sort(); return v[int(0.025 * B)], v[int(0.975 * B) - 1]

def tipos(r, L):
    por = collections.defaultdict(collections.Counter)
    for (i, t1, t2), n in r['tipos'][L].items(): por[i][(t1, t2)] += n
    tot = sum(sum(x.values()) for x in por.values())
    if not tot: return None, 0, None
    peor = min((max(x.values()) / sum(x.values()) for x in por.values() if sum(x.values()) >= 20), default=None)
    return sum(max(x.values()) for x in por.values()) / tot, tot, peor

informe = {}; candidatos = []; pocas = []
for uri, r in sorted(rutas.items(), key=lambda x: -x[1]['n']):
    n = r['n']
    if n < 50: continue
    if n < minimo: pocas.append((uri, n))
    A = collections.Counter()
    for x in r['pet'].values():
        for L, k in x.items():
            if isinstance(L, tuple): A[L] += k
    en_bucle = sum(x.get('_bucle', 0) for x in r['pet'].values())
    print(f"\n== {uri}: {n} muestras en {len(r['pet'])} peticiones (perdidas {r['perdidas']}); exactas {r['exactas'] / n:.1%}; " +
          ', '.join(f"{k} {r['clase'][k] / n:.1%}" for k in ('vm', 'auxiliar', 'interna', 'sin_php', 'tras_peticion')) +
          f"; vm+auxiliar dentro de algun bucle (union) {en_bucle / n:.1%}; recursiva {r['recursiva'] / n:.1%}; fuera de la cache {r['no_cache'] / n:.1%}; instruccion distinta en r15 y en el marco (fuera de la VM) {r['discrepa'] / n:.1%}")
    print('  auxiliares: ' + ', '.join(f'{s} {k / n:.1%}' for s, k in r['sym'].most_common(6)))
    print('  funciones (vm+auxiliar propias): ' + ', '.join(f'{f.rsplit("/", 1)[-1]} {k / n:.1%}' for f, k in r['propia'].most_common(5)))
    filas = []
    for L, k in A.most_common(top):
        lo, hi = intervalo(r, L); est, ne, peor = tipos(r, L)
        cand = n >= minimo and k / n >= 0.02 and lo is not None and lo >= 0.015
        if cand: candidatos.append((uri, L, k / n))
        filas.append({'bucle': f'{L[0]} [{L[1]}-{L[2]}]', 'A': k / n, 'intervalo': [lo, hi], 'tipos_estables': est, 'peor_instruccion': peor, 'muestras_exactas': ne,
                      'inclusivo': r['incl'][L] / n, 'interna_desde': r['interna'][L] / n, 'candidato': cand})
        print(f"  A {k / n:6.2%} [{(lo or 0):.2%}-{(hi or 0):.2%}]  tipos {('%.0f%%' % (100 * est)) if est is not None else '  -'} ({ne})  incl {r['incl'][L] / n:6.2%}  interna {r['interna'][L] / n:6.2%}  {'CANDIDATO ' if cand else ''}{L[0]} [{L[1]}-{L[2]}]")
    informe[uri] = {'muestras': n, 'peticiones': len(r['pet']), 'clases': {k: r['clase'][k] / n for k in r['clase']}, 'exactas': r['exactas'] / n, 'en_bucle': en_bucle / n,
                    'recursiva': r['recursiva'] / n, 'auxiliares': [[s, k / n] for s, k in r['sym'].most_common(10)], 'bucles': filas}
st = sum(r['sin_tabla'] for r in rutas.values()); tt = sum(r['n'] for r in rutas.values())
if st > 0.01 * tt: print(f'\nAVISO: {st} muestras ({st / tt:.1%}) con la funcion de arriba sin tabla de bucles: el archivo se vacio a mitad de un proceso; la medicion no vale')
print('\n== Candidatos (criterio previo):', len(candidatos))
for uri, L, a in candidatos: print(f"  {a:.2%} {uri} {L[0]} [{L[1]}-{L[2]}]")
if pocas: print('Evidencia insuficiente (menos de %d muestras): ' % minimo + ', '.join(f'{u} ({k})' for u, k in pocas))
if sal: json.dump({'rutas': informe, 'candidatos': [[u, list(L), a] for u, L, a in candidatos], 'insuficientes': pocas}, open(sal, 'w'), indent=1, ensure_ascii=False)
