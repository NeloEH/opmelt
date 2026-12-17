#!/usr/bin/env python3
# cpu.php 15 veces alternadas (PHP, nativo, JIT) en el mismo nucleo; mediana de cada prueba.
import os, re, statistics as st, subprocess
B = {'PHP': ({}, []), 'nativo': ({'NATIVO_LIB': '/obra/uno.so'}, None), 'JIT': ({}, ['-d', 'opcache.jit=tracing', '-d', 'opcache.jit_buffer_size=128M'])}
R = {k: {} for k in B}
for i in range(15):
    for k, (e, o) in B.items():
        c = ['n'] if o is None else ['php', '-d', 'opcache.enable_cli=1', '-d', 'opcache.file_update_protection=0'] + o
        x = subprocess.run(['taskset', '-c', '2'] + c + ['cpu.php'], cwd='/trabajo/pruebas', env={**os.environ, **e}, capture_output=True, text=True); 
        for n, v in re.findall(r'^(\w+)\s+([\d.]+) ms', x.stdout + x.stderr, re.M): R[k].setdefault(n, []).append(float(v))
print(f"{'':12}" + ''.join(f'{k:>10}' for k in B) + '  nativo/PHP')
for n in R['PHP']: m = {k: st.median(R[k][n]) for k in B}; print(f'{n:12}' + ''.join(f'{m[k]:10.1f}' for k in B) + f"{m['nativo']/m['PHP']:10.2f}")
