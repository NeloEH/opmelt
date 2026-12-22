#!/usr/bin/env python3
# perfil-cpu-informe.py [carpeta]: reparto exclusivo (cada muestra a una sola categoria, por la direccion que se ejecutaba) de lo que dejo perfil-cpu.py.
# El texto de PHP y el de la biblioteca estan en paginas de 2 MB anonimas: se atribuyen por direccion con el mapa del trabajador, no con los nombres de perf.
# PHP oficial no trae simbolos: se usan los de /obra/motor/fpm-igual (misma fuente y compilador; sus 4.148 funciones exportadas estan en las mismas
# direcciones, y las 1.614.693 instrucciones de .text son las mismas una a una salvo desplazamientos hacia .rodata). La biblioteca se lee con su copia compilada con -g (SIMB=, mismo .text byte a byte) para separar las rutinas de apoyo incrustadas.
import bisect, collections, glob, json, os, re, statistics as st, subprocess, sys
D = sys.argv[1] if len(sys.argv) > 1 else '/obra/perfil-cpu'
PHP_SIMB = '/obra/motor/fpm-igual'; LIB_SIMB = os.environ.get('SIMB', '/obra/sel68g.so')
def corre(*a, **k): return subprocess.run(a, capture_output=True, text=True, check=True, **k)
def ident(f): return re.search(r'Build ID: (\w+)', corre('readelf', '-n', f).stdout)[1]
def tabla(f):   # funciones ordenadas por direccion, con tamano y archivo de origen; guardada por la identidad del binario
    c = f'{D}/simbolos-{os.path.basename(f)}-{ident(f)}.json'
    if os.path.exists(c): return json.load(open(c))
    t = []
    for l in corre('nm', '-S', '--defined-only', f).stdout.splitlines():
        x = l.split()
        if len(x) == 4 and x[2] in 'tTwW' and int(x[1], 16): t.append([int(x[0], 16), int(x[1], 16), x[3]])
    t.sort(); a = corre('addr2line', '-e', f, input='\n'.join(hex(x[0]) for x in t)).stdout.splitlines()
    for x, y in zip(t, a): x.append(y.split(':')[0])
    json.dump(t, open(c, 'w')); return t
TPHP = tabla(PHP_SIMB); IPHP = [x[0] for x in TPHP]
def nombre_php(v):
    i = bisect.bisect_right(IPHP, v) - 1
    if i >= 0 and v < TPHP[i][0] + TPHP[i][1]: return TPHP[i][2].split('.')[0], TPHP[i][3]
    return '?', '?'
# Grupos por el nombre de la funcion (el archivo de origen que da addr2line falta en 8.500 de 18.338); el archivo solo como ultimo recurso.
REGLAS = [
    (r'execute_ex$', 'VM: interprete (execute_ex)'),
    (r'(ZEND_.*_HANDLER|.*_SPEC(_.*)?|zend_vm_.*)$', 'VM: manejadores y ayudantes llamados aparte'),
    (r'(_e(m|c|re)alloc|_efree|_safe_e|_estr|zend_mm_|_e(m|f)\w*_\d|_emalloc_|_efree_|zend_set_memory|zend_memory).*', 'Zend: asignador de memoria'),
    (r'(accel_|zend_accel|persistent_|zend_persist|zend_shared_|zend_file_cache|validate_timestamp|zend_optimizer|zend_jit|opcache).*', 'OPcache'),
    (r'(_?zend_hash|zend_array_|zend_symtable|_zend_handle_numeric|zend_new_array|_zend_new_array|zend_ht_|php_array_).*', 'Zend: tablas hash y arrays'),
    (r'(zend_string|zend_str|smart_str|zend_interned|zend_init_interned|zendi_|zend_compare|compare_function|concat_function|zend_binary|zend_\w*_to_str|_zend_print|zend_strtod|zend_dtoa|zend_gcvt|zend_long_to|zend_double_to|zend_u?long_to|zend_is_true|zend_make_printable|is_numeric|_is_numeric|zend_ini_parse|(add|sub|mul|div|mod|pow|concat|compare|is_identical|is_not_identical|is_equal|is_not_equal|is_smaller|is_smaller_or_equal|bitwise_\w+|shift_\w+|boolean_\w+|increment|decrement)_function$|zend_parse_number|zend_fast_equal|string_compare|zend_ulong_to).*', 'Zend: operadores y textos'),
    (r'(zend_std_|zend_objects?_|object_|zend_lookup_class|zend_fetch_class|zend_do_link|zend_update_class|zend_get_properties|zend_\w*propert|zend_read_|zend_update_|zend_class_|zend_declare|do_bind|zend_inheritance|zend_get_constant|zend_get_class_constant|zend_check_|zend_instanceof|instanceof_|zend_build_properties|zend_lazy|zend_enum|rebuild_object|zend_get_property|zend_\w*_object).*', 'Zend: objetos y clases'),
    (r'(zend_gc_|gc_|zend_gc).*', 'Zend: recolector de ciclos'),
    (r'(zend_call|zend_execute|zend_vm_stack|zend_init_|zend_fetch_|zend_verify_|zend_\w*arg|i_init|zend_handle_|zend_throw|zend_exception|zend_error|zend_generator|zend_closure|zend_fcall|zend_is_callable|zend_release_fcall|zend_cleanup|zend_free_|zend_wrong|zend_undefined|init_func_run_time_cache|zend_attach|zend_detach|zend_observer).*', 'Zend: apoyo de la ejecucion'),
    (r'(zif_preg|php_pcre|pcre2_|preg_|pce_|_pcre).*', 'Funciones internas: expresiones regulares'),
    (r'(zif_(un)?serialize|php_var_|var_push|var_destroy|php_(un)?serialize|object_common|process_nested|var_).*', 'Funciones internas: serialize/unserialize'),
    (r'(mysqlnd|php_mysqlnd|zif_mysqli|zim_mysqli|mysqli|pdo|zim_PDO|php_pdo|_pdo).*', 'Funciones internas: MySQL'),
    (r'(_?php_stream|php_plain_files|php_stdiop|zif_f(open|read|write|close|ile_exists|ile_get|ile_put)|zif_is_(file|dir)|zif_realpath|php_sys_stat|virtual_|tsrm_realpath|realpath_cache|expand_filepath|php_fopen|php_resolve_path|zend_resolve_path|php_check_open|php_stat|zif_stat|zif_filemtime|zif_glob|php_glob).*', 'Funciones internas: archivos y flujos'),
    (r'(fpm_|fcgi_|sapi_|php_request_|php_output_|php_header|php_execute_script|php_module|php_register_variable|php_hash_environment|php_default_|php_ini_|main_|php_handle|sapi|zend_activate|zend_deactivate|php_free_shutdown|shutdown_|zend_shutdown|php_call_shutdown|init_executor|shutdown_executor|zend_interned_strings_deactivate).*', 'Servidor y arranque/fin de peticion'),
    (r'(zend_compile|zend_language|zend_ast|zendparse|lex_scan|pass_two|zend_emit|zend_op_array|init_op_array|destroy_op_array|compile_file|zend_compile_file).*', 'Zend: compilar PHP'),
    (r'zend.*', 'Zend: otros'),
    (r'zi[fm]_.*', 'Funciones internas: resto'),
]
REGLAS = [(re.compile(a), b) for a, b in REGLAS]
def grupo_php(s, f):
    if s == '?': return 'PHP: sin nombre'
    for a, b in REGLAS:
        if a.match(s): return b
    return 'Funciones internas: resto' if f in ('', '??') or not f.startswith('zend') else 'Zend: otros'
L2L = {}
def grupos_lib(vs):   # direccion de la biblioteca -> codigo generado, rutina de apoyo (rt.c/rt.h, incrustada o no) o puerta
    vs = [v for v in vs if v not in L2L]
    if not vs: return
    o = corre('addr2line', '-a', '-i', '-f', '-e', LIB_SIMB, input='\n'.join(hex(v) for v in vs)).stdout.splitlines()
    cur = None; fr = []
    def cierra():
        if cur is None: return
        f = fr[0][1] if fr else '?'
        L2L[cur] = ('Nativo: rutinas de apoyo (rt.c)' if f.startswith(('rt.c', 'rt.h')) else 'Nativo: codigo generado' if f.startswith('t') and f[1:6].isdigit()
                    else 'Nativo: cabeceras de Zend incrustadas' if f.endswith('.h') else 'Nativo: puertas y otros')   # el marco mas interior decide
    for l in o:
        if l.startswith('0x'): cierra(); cur = int(l, 16); fr = []
        elif ':' in l and not l.startswith('?'): fr.append((l, os.path.basename(l.split(':')[0])))
        elif l.startswith('??:'): pass
    cierra()
CARGA = {}
def cargas(p):   # segmentos ejecutables (PT_LOAD con X) del ELF, por direccion virtual; el primero que se carga debe tener direccion y desplazamiento 0
    if p not in CARGA:
        L = [x.split() for x in corre('readelf', '-lW', p).stdout.splitlines() if x.strip().startswith('LOAD')]
        assert int(L[0][1], 16) == 0 and int(L[0][2], 16) == 0, ('primer PT_LOAD con desplazamiento', p)
        CARGA[p] = [(int(x[2], 16), int(x[2], 16) + int(x[5], 16)) for x in L if 'E' in ''.join(x[6:-1])]
    return CARGA[p]
def imagenes(maps):   # por archivo: base = su trozo con desplazamiento 0; vale toda direccion que caiga en un segmento ejecutable suyo (el remapeado a 2 MB queda sin nombre)
    b = {}
    for l in open(maps):
        x = l.split()
        if len(x) >= 6 and x[5].startswith('/') and int(x[2], 16) == 0 and x[5] not in b: b[x[5]] = int(x[0].split('-')[0], 16)
    r = []
    for p, base in b.items():
        try: r += [(base + a, base + z, base, p) for a, z in cargas(p)]
        except (subprocess.CalledProcessError, IndexError): pass   # no es un ELF (archivos de datos)
    return sorted(r)
def reparte(data, maps):
    im = imagenes(maps); ini = [x[0] for x in im]; g = collections.Counter(); sim = collections.Counter(); lib = []
    q = corre('perf', 'script', '-G', '-i', data, '-F', 'ip,period'); out = q.stdout.split()   # -G: sin las pilas, si las hay
    perdidas = sum(int(x) for x in re.findall(r'lost (\d+)', q.stderr))
    m = [(int(out[i + 1], 16), int(out[i])) for i in range(0, len(out) - 1, 2)]   # perf escribe el periodo y luego la direccion
    pend = []
    for ip, per in m:
        if ip >= 0xffff800000000000: g['Nucleo del sistema'] += per; continue
        i = bisect.bisect_right(ini, ip) - 1
        if i < 0 or ip >= im[i][1]: g['Fuera de los segmentos ejecutables conocidos'] += per; continue
        a, z, base, p = im[i]; v = ip - base; n = os.path.basename(p)
        if n == 'php-fpm':
            s, f = nombre_php(v); c = grupo_php(s, f); g[c] += per; sim[(c, s)] += per
        elif re.match(r'.*\.so$', n) and os.path.dirname(p) == '/obra': pend.append((v, per))
        elif n in ('nativo.so', 'opmelt.so'): g['Extension Opmelt (opmelt.so)'] += per
        elif n.startswith(('libc.so', 'libm.so', 'ld-linux')): g['libc y cargador'] += per; sim[('libc y cargador', n)] += per
        else: g['Otras bibliotecas: ' + n.split('.so')[0]] += per
    grupos_lib({v for v, _ in pend})
    for v, per in pend: g[L2L.get(v, 'Nativo: puertas y otros')] += per
    return g, sim, len(m), perdidas
res = collections.defaultdict(lambda: [collections.Counter(), collections.Counter(), 0, [], [], [], 0, [0, 0]])
def cuota(g, pre): t = sum(g.values()); return 100 * sum(v for c, v in g.items() if c.startswith(pre)) / t if t else 0
for f in sorted(glob.glob(f'{D}/*.data')):
    n, pag, k = os.path.basename(f)[:-5].rsplit('-', 2); c = json.load(open(f[:-5] + '.cpu'))
    g, s, m, pe = reparte(f, f[:-5] + '.maps'); r = res[(n, pag)]; r[6] += pe; us = c.get('usuario_sistema_ticks', [0, 0]); r[7][0] += us[0]; r[7][1] += us[1]; r[0].update(g); r[1].update(s); r[2] += m; r[3] += c['sin_perf']; r[4] += c['con_perf']; r[5].append((cuota(g, 'VM: interprete'), cuota(g, 'VM: manejadores'), cuota(g, 'Nativo')))
VER = int(os.environ.get('VER', 0))   # VER=8: las 8 funciones mas caras de cada grupo
NOM = {'base': 'PHP oficial', 'control': 'extension sola', 'nativo': 'extension + biblioteca'}
for pag in sorted({p for _, p in res}):
    print(f'\n######## {pag.replace("_", " ")}')
    for n in ('base', 'control', 'nativo'):
        if (n, pag) not in res: continue
        g, s, m, sin, con, rk, pe, us = res[(n, pag)]; T = sum(g.values()); ms = st.median(con); mu = st.mean(con); mm = T / 1e6 / len(con)
        print(f'\n== {NOM[n]}: {m:,} muestras ({pe} perdidas); CPU por peticion, mediana: {st.median(sin):.1f} ms sin perf, {ms:.1f} ms con perf')
        print('  por reinicio (interprete / manejadores aparte / nativo, %):', '  '.join(f'{a:.0f}/{b:.0f}/{c:.1f}' for a, b, c in rk))
        print(f'  media de las mismas peticiones: {mu:.1f} ms de CPU, {mm:.1f} ms en muestras; CPU no representado por las muestras: {100 * (1 - mm / mu):.0f} % (perf no muestrea el nucleo aqui)' + (f'; segun /proc, sistema {100 * us[1] / sum(us):.0f} % del CPU' if sum(us) else ''))
        for c, v in g.most_common():
            print(f'  {100 * v / T:5.1f} %  {mm * v / T:6.2f} ms  {c}')
            if VER > 0: print('          ', ', '.join([f'{x[1]} {100 * w / T:.1f}' for x, w in s.most_common() if x[0] == c][:VER]))
