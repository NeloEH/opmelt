#!/usr/bin/env python3
# Orden de /admin/content en cada servidor y consultas SQL que lo producen.
import re, subprocess
src = open('/trabajo/pruebas/compara-admin.py').read(); i = src.index('def sesion'); j = re.search(r'\n(?!def |\s)\S', src[i:]).start() + i
ns = {}; exec(src[:j], ns)
def sql(q): return subprocess.run(['mariadb','--skip-ssl','-hdb','-uroot','-plocal','-N','drupal','-e',q],capture_output=True,text=True).stdout
s = {}
for p in (8601, 8602): r = ns['sesion'](p, True); s[p] = r[0] if isinstance(r, tuple) else r
def ids(p): return re.findall(r'hreflang="en">[^<]*?(\d+)</a>', s[p].open(f'http://localhost:{p}/admin/content').read().decode())[:8]
q = {}; ids(8601); ids(8602)
for p in (8601, 8602):
    sql("set global log_output='TABLE'; truncate mysql.general_log; set global general_log=1"); print(p, ids(p)); sql('set global general_log=0')
    q[p] = [l for l in sql("select convert(argument using utf8mb4) from mysql.general_log order by event_time").split('\n') if 'node_field_data' in l]
print('consultas', {p: len(v) for p, v in q.items()}, 'iguales:', q[8601] == q[8602])
for p in q: print(p, [l[:60] + ' ... ' + l[-230:] for l in q[p] if 'LIMIT' in l or 'ORDER' in l][:3])
