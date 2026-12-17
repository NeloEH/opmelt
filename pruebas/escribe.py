#!/usr/bin/env python3
# Crea, edita, consulta y borra un articulo de prueba por la web, en el servidor normal y en el nativo, y comprueba la base de datos.
import html, json, re, subprocess, urllib.error, urllib.parse, urllib.request
src = open('/trabajo/pruebas/compara-admin.py').read(); i = src.index('def sesion'); j = re.search(r'\n(?!def |\s)\S', src[i:]).start() + i
ns = {}; exec(src[:j], ns)
def abre(p, dr): r = ns['sesion'](p, dr); return r[0] if isinstance(r, tuple) else r
def sql(b, q): return subprocess.run(['mariadb', '--skip-ssl', '-hdb', '-uroot', '-plocal', '-N', b, '-e', q], capture_output=True, text=True).stdout.strip()
TX = 'Montaña «ñandú» & <b>prueba</b> 日本 \'"'
def campos(h, ident):
    f = re.search(r'<form[^>]*' + ident + r'.*?</form>', h, re.S)[0]; d = []
    for t in re.findall(r'<input[^>]*>', f):
        g = lambda a: html.unescape((re.search(r'\b' + a + r'="([^"]*)"', t) or [0, ''])[1])
        if not g('name') or g('type') in ('submit', 'file', 'button') or (g('type') in ('checkbox', 'radio') and 'checked' not in t): continue
        d.append((g('name'), g('value') or ('1' if g('type') == 'checkbox' else '')))
    for n, v in re.findall(r'<textarea[^>]*name="([^"]+)"[^>]*>(.*?)</textarea>', f, re.S): d.append((n, html.unescape(v.lstrip('\n'))))
    for n, o in re.findall(r'<select[^>]*name="([^"]+)"[^>]*>(.*?)</select>', f, re.S):
        s = re.search(r'value="([^"]*)" selected', o); d.append((n, s[1] if s else ''))
    return dict(d)
def drupal(p):
    o = abre(p, True); u = f'http://localhost:{p}'; env = lambda r, d: o.open(u + r, urllib.parse.urlencode(d).encode())
    d = campos(o.open(u + '/node/add/article').read().decode(), 'node-article'); d |= {'title[0][value]': f'Prueba {TX}', 'body[0][value]': f'<p>Cuerpo {p}</p>', 'op': 'Save'}; d.pop('preview', None)
    r = env('/node/add/article', d); h = r.read().decode(); n = sql('drupal', "select max(nid) from node"); t1 = sql('drupal', f'select title from node_field_data where nid={n}')
    d = campos(o.open(f'{u}/node/{n}/edit').read().decode(), 'node-article'); d |= {'title[0][value]': f'Editado {TX}', 'op': 'Save'}; env(f'/node/{n}/edit', d).read()
    v = o.open(f'{u}/node/{n}').read().decode(); t2 = sql('drupal', f'select title from node_field_data where nid={n}')
    d = campos(o.open(f'{u}/node/{n}/delete').read().decode(), 'delete'); d['op'] = 'Delete'; env(f'/node/{n}/delete', d).read()
    return dict(creado=t1 == f'Prueba {TX}', mensaje='has been created' in h, editado=t2 == f'Editado {TX}', visible=html.escape(f'Editado {TX}', quote=False)[:20] in v, borrado=sql('drupal', f'select count(*) from node where nid={n}') == '0')
def wp(p):
    o = abre(p, False); u = f'http://localhost:{p}'; nonce = o.open(u + '/wp-admin/admin-ajax.php?action=rest-nonce').read().decode()
    def api(m, r, d=None): return json.load(o.open(urllib.request.Request(u + '/wp-json/wp/v2' + r, json.dumps(d).encode() if d else None, {'X-WP-Nonce': nonce, 'Content-Type': 'application/json'}, method=m)))
    a = api('POST', '/posts', dict(title=f'Prueba {TX}', content=f'<p>Cuerpo {p}</p>', status='publish')); n = a['id']; t1 = sql('wp', f'select post_title from wp_posts where ID={n}')
    api('POST', f'/posts/{n}', dict(title=f'Editado {TX}')); t2 = sql('wp', f'select post_title from wp_posts where ID={n}'); v = o.open(a['link']).read().decode()
    b = api('DELETE', f'/posts/{n}?force=true'); return dict(creado='Montaña' in t1, editado=t2.startswith('Editado Montaña'), texto=t2, visible='Editado Montaña' in html.unescape(v), borrado=b.get('deleted') and sql('wp', f'select count(*) from wp_posts where ID={n}') == '0')
for nom, f, ps in (('Drupal', drupal, (8601, 8602)), ('WordPress', wp, (8603, 8604))):
    for p in ps:
        try: print(nom, p, 'normal' if p in ps[:1] else 'NATIVO', f(p))
        except Exception as e: print(nom, p, 'FALLO', type(e).__name__, e)
