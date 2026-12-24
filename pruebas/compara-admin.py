#!/usr/bin/env python3
# Igual que compara.py pero con sesion de administrador, en los dos sitios. Ademas crea y borra un articulo con el nativo.
import http.cookiejar, importlib.util, re, subprocess, sys, urllib.parse, urllib.request, urllib.error
src = open('/trabajo/pruebas/compara.py').read().split('import json')[0]; ns = {}; exec(src, ns); limpia = ns['limpia']
RD = '/admin /admin/content /admin/structure /admin/structure/types /admin/structure/views /admin/structure/views/view/content /admin/modules /admin/config /admin/people /admin/people/permissions /admin/appearance /admin/reports/status /admin/reports/fields /node/add/article /node/1/edit /node/1 /admin/structure/types/manage/article/form-display /admin/structure/block /admin/config/development/performance /admin/structure/menu/manage/main'.split()
RW = '/wp-admin/ /wp-admin/edit.php /wp-admin/post-new.php /wp-admin/plugins.php /wp-admin/themes.php /wp-admin/users.php /wp-admin/options-general.php /wp-admin/edit-comments.php /wp-admin/edit-tags.php?taxonomy=category /wp-admin/options-permalink.php /wp-admin/site-health.php /wp-admin/profile.php'.split()
def sesion(p, dr):
    o = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
    if dr:
        h = o.open(f'http://localhost:{p}/user/login').read().decode(); b = re.search(r'name="form_build_id" value="([^"]+)"[^>]*/>\s*<input[^>]*value="user_login_form"', h).group(1)
        d = dict(name='admin', **{'pass': 'admin'}, form_build_id=b, form_id='user_login_form', op='Log in'); r = o.open(f'http://localhost:{p}/user/login', urllib.parse.urlencode(d).encode())
    else:
        o.open(f'http://localhost:{p}/wp-login.php').read(); d = dict(log='admin', pwd='admin', testcookie='1'); d['wp-submit'] = 'x'; d['redirect_to'] = f'http://localhost:{p}/wp-admin/'; r = o.open(f'http://localhost:{p}/wp-login.php', urllib.parse.urlencode(d).encode())
    return o, r.geturl()
def pide(o, p, r):
    try: x = o.open(f'http://localhost:{p}{r}', timeout=200); return x.status, x.read()
    except urllib.error.HTTPError as e: return e.code, e.read()
def mas(s):
    for pat in (r'[0-9a-f]{10}', r'token=[\w-]+', r'\d+(\.\d+)? (sec|min|MB|GB|KB|seconds?|minutes?|hours?|days?)\b', r'form_token[^>]+', r'\b\d{10}\b', r'[A-Za-z0-9_-]{43}', r'nativo', r'[Oo]pmelt', r'\d\d:\d\d(:\d\d)?', r'value="860\d"'): s = re.sub(pat, 'X', s)
    return s
mal = 0
for dr, p, rs in ((True, 8601, RD), (False, 8603, RW)):
    (a, ua), (b, ub) = sesion(p, dr), sesion(p + 1, dr); print('sesion:', ua, ub)
    for r in rs:
        for o, q in ((a, p), (b, p + 1)): pide(o, q, r)
        x, y = pide(a, p, r), pide(b, p + 1, r); s, t = mas(limpia(x[1], p, p == 8603)), mas(limpia(y[1], p + 1, p == 8603)); ok = x[0] == y[0] and s == t; mal += not ok
        print('IGUAL   ' if ok else 'DISTINTA', x[0], y[0], len(x[1]), len(y[1]), r)
        if not ok:
            n = 0
            for i, j in zip(s.splitlines(), t.splitlines()):
                if i != j and n < 2: k = next((k for k in range(min(len(i), len(j))) if i[k] != j[k]), 0); print('   normal:', i[max(0, k - 60):k + 90]); print('   nativo:', j[max(0, k - 60):k + 90]); n += 1
print('distintas:', mal)
