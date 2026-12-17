#!/usr/bin/env python3
# Que instrucciones PHP se ejecutan mas y cuantas acaban en el manejador de Zend (biblioteca con -DPERFIL). mezcla.py <biblioteca>
import json, re, sys, urllib.request, collections
def pide(u): return urllib.request.urlopen('http://localhost:' + u).read()
nom = {int(m[2]): m[1] for m in re.finditer(r'#define ZEND_(\w+)\s+(\d+)$', open('/usr/local/include/php/Zend/zend_vm_opcodes.h').read(), re.M) if not m[1].startswith('VM_')}
man = {int(l.split()[0]): l.split()[1] for l in open(f'/obra/c-{sys.argv[1]}/manejadores.txt')}
for u in ('8604/', '8602/user/login', '8602/node/1'):
    pide(u); pide('8602/_perfil.php')
    pide(u); d = {int(k): v for k, v in json.loads(pide('8602/_perfil.php')).items()}
    t = collections.Counter({nom.get(k - 7000, '?'): v for k, v in d.items() if k >= 7000}); l = collections.Counter()
    for k, v in d.items():
        if k < 7000: l[man.get(k, '?')] += v
    T = sum(t.values()); print('==', u, f'{T:,} instrucciones, {sum(l.values()):,} por Zend')
    for k, v in t.most_common(48): print(f'{k:26}{v:9,} {100*v/T:5.1f} %   por Zend {100*l[k]/v:5.0f} %')
