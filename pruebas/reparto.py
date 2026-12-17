#!/usr/bin/env python3
# reparto.py <perfil callgrind A(9)> <B(1)> : de donde salen las instrucciones de una peticion
import re, sys, collections
def lee(p):
    nom = {}; obj = {}; cur = None; co = None; r = collections.Counter(); m1 = collections.Counter(); o = {}; salta = False
    for l in open(p, errors='replace'):
        if l.startswith('ob='):
            m = re.match(r'ob=\((\d+)\)(?: (.*))?', l); obj.setdefault(m[1], m[2]); co = obj[m[1]]
        elif l.startswith('cob='):
            m = re.match(r'cob=\((\d+)\)(?: (.*))?', l); obj.setdefault(m[1], m[2])
        elif l.startswith('fn='):
            m = re.match(r'fn=\((\d+)\)(?: (.*))?', l); nom.setdefault(m[1], m[2]); cur = nom[m[1]]; o[cur] = co
        elif l.startswith('cfn='):
            m = re.match(r'cfn=\((\d+)\)(?: (.*))?', l); nom.setdefault(m[1], m[2])
        elif l.startswith('calls='): salta = True
        elif l[0] in '0123456789+-*':
            if salta: salta = False; continue
            q = l.split(); r[cur] += int(q[1]); m1[cur] += int(q[4]) if len(q) > 4 else 0
    return r, m1, o
a, am, o = lee(sys.argv[1]); b, bm, _ = lee(sys.argv[2])
d = {k: (a[k] - b[k]) / 8 for k in a}; m = {k: (am[k] - bm[k]) / 8 for k in am}; T = sum(d.values()); M = sum(m.values())
g = collections.Counter(); gm = collections.Counter()
def grupo(k):
    ob = (o.get(k) or '').split('/')[-1]
    if 'web.so' in ob or 'prueba.so' in ob: return 'codigo nativo (web.so)'
    if 'php-fpm' in ob: return 'VM execute_ex' if k.startswith('execute_ex') else 'manejador suelto ZEND_*' if '_HANDLER' in k or 'ZEND_' in k[:5] else 'motor php'
    return ob
for k in d: g[grupo(k)] += d[k]; gm[grupo(k)] += m[k]
for k, v in g.most_common(9): print(f'{k:32}{v:14,.0f} {100*v/T:5.1f} %   fallos I1 {gm[k]:11,.0f} {100*gm[k]/M:5.1f} %')
print(); 
for k, v in sorted(d.items(), key=lambda x: -x[1])[:int(sys.argv[3]) if len(sys.argv) > 3 else 45]: print(f'{k[:70]:72}{v:12,.0f} {100*v/T:5.1f} %')
