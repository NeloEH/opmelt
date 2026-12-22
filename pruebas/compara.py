#!/usr/bin/env python3
# Compara cada ruta en el PHP normal (puerto) y en el nativo (puerto+1). Caches de Drupal vaciadas antes de cada peticion.
import re, subprocess, sys, urllib.request, urllib.error, http.client
cons = "truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;"
def pide(p, r):
    try: x = urllib.request.urlopen(f"http://localhost:{p}{r}", timeout=120); return x.status, x.read()
    except urllib.error.HTTPError as e: return e.code, e.read()
    except Exception as e: return 0, repr(e).encode()
def limpia(b, p):
    s = re.sub(r'localhost(:|%3A|%253A)860[1-4]', 'HOST', b.decode('utf8', 'replace'))
    for pat in (r'\\u0022form-[A-Za-z0-9_-]+\\u0022', r'data-drupal-selector="form-[^"]+"', r'id="form-[^"]+"', r'form-[A-Za-z0-9_-]{43}', r'"permissionsHash":"[0-9a-f]+"', r'nonce["=:\\]+[0-9a-f]{10}', r'_wpnonce=[0-9a-f]{10}', r'[0-9a-f]{10}(?=" /><input type="hidden" name="_wp_http)', r'js-view-dom-id-[0-9a-f]{64}', r'"view_dom_id":"[0-9a-f]+"', r'views_dom_id:[0-9a-f]+', r'--[A-Za-z0-9_-]{11}(?=")', r'name="form_token" value="[^"]+"', r'token=[A-Za-z0-9_-]{43}', r'<lastBuildDate>.*?</lastBuildDate>'): s = re.sub(pat, 'X', s)
    return s
import json
i = json.loads(pide(8602, '/_info.php')[1].decode().rsplit('}[', 1)[0] + '}'); tot = i['instrucciones_enlazadas'] + i['instrucciones_sin_version']
if not i['activo']: print('AVISO: el servidor 8602/8604 esta en modo grabar o sin codigo nativo')
mal = 0
for l in open(sys.argv[1]):
    p, r = l.split(); p = int(p); res = []
    for q in (p, p + 1):
        if p == 8601: subprocess.run(['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', 'drupal', '-e', cons], check=True)
        res.append(pide(q, r))
    a, b = (limpia(x[1], q) for x, q in zip(res, (p, p + 1))); ok = res[0][0] == res[1][0] and a == b; mal += not ok
    print(('IGUAL   ' if ok else 'DISTINTA'), res[0][0], res[1][0], len(res[0][1]), len(res[1][1]), ('Drupal' if p == 8601 else 'WordPress'), r)
    if not ok:
        open(f'/obra/dif-a.html', 'w').write(a); open(f'/obra/dif-b.html', 'w').write(b)
        for x, y in zip(a.splitlines(), b.splitlines()):
            if x != y: print('   normal:', x[:200]); print('   nativo:', y[:200]); break
print('distintas:', mal)
i = json.loads(pide(8602, '/_info.php')[1].decode().rsplit('}[', 1)[0] + '}'); tot = i['instrucciones_enlazadas'] + i['instrucciones_sin_version']
print(f"nativo: {i['enlazadas']} funciones, {100 * i['instrucciones_enlazadas'] / max(1, tot):.2f} % de las instrucciones cargadas")
