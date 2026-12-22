#!/usr/bin/env python3
# perfil-pilas.py <carpeta> : quien llama a las funciones calientes, con las pilas que grabo perfil-cpu.py con PILAS=dwarf (diagnostico en paginas de 4 KB).
# Para cada funcion objetivo: tiempo propio por peticion, reparto por llamante inmediato y por el par llamante/llamante del llamante, y de donde viene:
# desde codigo nativo (hay un marco de la biblioteca), desde el interprete (execute_ex) u otro. Y la calidad de las pilas: cuantas llegan al
# arranque del script (php_execute_script_ex). Son tiempos muestreados, no numero de llamadas.
import collections, glob, json, os, re, statistics as st, subprocess, sys
D = sys.argv[1]; sys.argv = [sys.argv[0], D]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'perfil-cpu-informe.py')).read().split('res = collections.defaultdict')[0])   # tablas y grupos
OBJ = re.compile(os.environ.get('OBJ', r'(zend_hash_find|zend_hash_find_known_hash|zend_hash_lookup|_zend_hash_find_known_hash|_emalloc(_\d+)?|_efree(_\d+)?|accel_init_interned_string_for_php|zend_array_destroy)$'))
FR = re.compile(r'^\s+([0-9a-f]+) (.*) \((.*)\)$')
def nombre(a, p):
    n = os.path.basename(p)
    if n == 'php-fpm': return nombre_php(a)[0]
    if p.startswith('/obra/') and n.endswith('.so'): return 'NATIVO'
    return n
NOM = {'base': 'PHP oficial', 'control': 'extension sola', 'nativo': 'extension + biblioteca'}
R = collections.defaultdict(lambda: {'tot': 0, 'pet': 0, 'llegan': 0, 'propio': collections.Counter(), 'llam': collections.defaultdict(collections.Counter), 'par': collections.defaultdict(collections.Counter), 'origen': collections.defaultdict(collections.Counter)})
for f in sorted(glob.glob(f'{D}/*.data')):
    n, pag, k = os.path.basename(f)[:-5].rsplit('-', 2); r = R[(n, pag)]; r['pet'] += len(json.load(open(f[:-5] + '.cpu'))['con_perf'])
    q = corre('perf', 'script', '-i', f, '-F', 'period,ip,sym,dso')
    for bloque in q.stdout.split('\n\n'):
        l = bloque.strip('\n').split('\n')
        if len(l) < 2: continue
        per = int(l[0].split()[0]); fr = [nombre(int(m[1], 16), m[3]) for m in (FR.match(x) for x in l[1:]) if m]
        if not fr: continue
        r['tot'] += per; r['llegan'] += per * any(x in ('php_execute_script_ex', 'php_execute_script', 'zend_execute_scripts', 'fpm_main', 'main') for x in fr)
        if not OBJ.match(fr[0]): continue
        o = re.sub(r'_\d+$', '_N', fr[0]); r['propio'][o] += per
        a = fr[1] if len(fr) > 1 else '(sin pila)'; b = fr[2] if len(fr) > 2 else '(sin pila)'
        r['llam'][o][a] += per; r['par'][o][f'{a} <- {b}'] += per
        i = next((j for j, x in enumerate(fr) if x in ('NATIVO', 'execute_ex')), None)
        r['origen'][o]['desde codigo nativo' if i is not None and fr[i] == 'NATIVO' else 'desde el interprete' if i is not None else 'otro / pila incompleta'] += per
for pag in sorted({p for _, p in R}):
    print(f'\n######## {pag.replace("_", " ")}')
    for n in ('base', 'control', 'nativo'):
        if (n, pag) not in R: continue
        r = R[(n, pag)]; T = r['tot']; ms = lambda v: v / 1e6 / r['pet']
        print(f"\n== {NOM[n]}: {ms(T):.1f} ms muestreados por peticion; pilas que llegan al arranque del script: {100 * r['llegan'] / T:.0f} %")
        for o, v in r['propio'].most_common():
            print(f"  {o}: {ms(v):.2f} ms ({100 * v / T:.1f} %)  ·  " + ', '.join(f'{x} {100 * w / v:.0f}%' for x, w in r['origen'][o].most_common()))
            print('     llamante:', ', '.join(f'{x} {100 * w / v:.0f}%' for x, w in r['llam'][o].most_common(6)))
            print('     par:     ', ', '.join(f'{x} {100 * w / v:.0f}%' for x, w in r['par'][o].most_common(4)))
