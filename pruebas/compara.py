#!/usr/bin/env python3
# Compara cada ruta en el PHP normal (puerto) y en el nativo (puerto+1): codigo, destino de la redireccion (sin seguirla) y cuerpo. Caches de Drupal
# vaciadas antes de cada peticion. Cuenta como distinta una ruta que da 5xx o no responde, aunque las dos lo hagan; sale con 1 si hay alguna distinta.
# COMPARA_DESPLAZA=n: con el puerto+n (otro servidor; sin mirar el nativo). COMPARA_GUARDADO=<carpeta>: con las respuestas guardadas ahi (<n>.res con
# «codigo destino», <n>.body; n = linea de la lista, desde 1) que dio el puerto+1, en lugar de pedirlas otra vez.
import os, re, subprocess, sys, http.client
cons = "truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;"
def pide(p, r):   # (codigo, destino, cuerpo), sin seguir redirecciones
    try:
        c = http.client.HTTPConnection('localhost', p, timeout=120); c.request('GET', r); x = c.getresponse(); b = x.read(); c.close()
        return x.status, x.getheader('Location') or '', b
    except Exception as e: return 0, '', repr(e).encode()
def limpia(b, p, wp=False):   # solo el origen de ese servidor; un enlace a otro puerto sale distinto. En WordPress, el 8603 (con el que se instalo) solo en los guid y la web del usuario, guardados
    s = b.decode('utf8', 'replace')
    if wp: s = re.sub(r'(<guid[^>]*>http://|"guid":\{"rendered":"http:\\/\\/|name="url" id="url" value="http://)localhost:8603(?![0-9])', r'\1HOST', s)
    s = re.sub(rf'localhost(:|%3A|%253A){p}(?![0-9])', 'HOST', s)
    for pat in (r'\\u0022form-[A-Za-z0-9_-]+\\u0022', r'data-drupal-selector="form-[^"]+"', r'id="form-[^"]+"', r'form-[A-Za-z0-9_-]{43}', r'"permissionsHash":"[0-9a-f]+"', r'nonce["=:\\]+[0-9a-f]{10}', r'_wpnonce=[0-9a-f]{10}', r'[0-9a-f]{10}(?=" /><input type="hidden" name="_wp_http)', r'js-view-dom-id-[0-9a-f]{64}', r'"view_dom_id":"[0-9a-f]+"', r'views_dom_id:[0-9a-f]+', r'--[A-Za-z0-9_-]{11}(?=")', r'name="form_token" value="[^"]+"', r'token=[A-Za-z0-9_-]{43}', r'<lastBuildDate>.*?</lastBuildDate>'): s = re.sub(pat, 'X', s)
    return s
import json
D = int(os.environ.get('COMPARA_DESPLAZA', 1)); G = os.environ.get('COMPARA_GUARDADO')
def guardado(n): c, _, u = open(f'{G}/{n}.res').read().strip().partition(' '); return int(c), u, open(f'{G}/{n}.body', 'rb').read()
if D == 1 and not G: i = json.loads(pide(8602, '/_info.php')[2].decode().rsplit('}[', 1)[0] + '}'); tot = i['instrucciones_enlazadas'] + i['instrucciones_sin_version']
if D == 1 and not G and not i['activo']: print('AVISO: el servidor 8602/8604 esta en modo grabar o sin codigo nativo')
mal = 0; fc = sys.argv[1].rsplit('.', 1)[0] + '-codigos.txt'; esp = open(fc).read().split() if os.path.exists(fc) else None   # codigo que da el PHP oficial en cada ruta
for n, l in enumerate(open(sys.argv[1]), 1):
    p, r = l.split(); p = int(p); res = []
    for q in (p, p + D):
        if G and q != p: res.append(guardado(n)); continue
        if p == 8601: subprocess.run(['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', cons], check=True)
        res.append(pide(q, r))
    a, b = (limpia(x[1].encode() + b'\n' + x[2], q, p == 8603) for x, q in zip(res, (p, p + D))); ok = res[0][0] == res[1][0] and a == b and all(100 <= x[0] < 500 for x in res) and (esp is None or str(res[0][0]) == esp[n - 1]); mal += not ok
    print(('IGUAL   ' if ok else 'DISTINTA'), res[0][0], res[1][0], ('' if esp is None or str(res[0][0]) == esp[n - 1] else f'(se esperaba {esp[n - 1]})'), len(res[0][2]), len(res[1][2]), ('Drupal' if p == 8601 else 'WordPress'), r)
    if not ok:
        open(f'/obra/dif-a.html', 'w').write(a); open(f'/obra/dif-b.html', 'w').write(b)
        for x, y in zip(a.splitlines(), b.splitlines()):
            if x != y: print('   normal:', x[:200]); print('   nativo:', y[:200]); break
print('distintas:', mal)
if D != 1 or G: sys.exit(1 if mal else 0)
i = json.loads(pide(8602, '/_info.php')[2].decode().rsplit('}[', 1)[0] + '}'); tot = i['instrucciones_enlazadas'] + i['instrucciones_sin_version']
print(f"nativo: {i['enlazadas']} funciones, {100 * i['instrucciones_enlazadas'] / max(1, tot):.2f} % de las instrucciones cargadas")
sys.exit(1 if mal else 0)
