#!/usr/bin/env python3
# cpu-proceso.py <archivo> <orden...>: ejecuta la orden y escribe en <archivo> el CPU (ms, usuario + sistema) del proceso lanzado y de los hijos que espero.
# Para php-fpm -D es el proceso que inicia los modulos y luego se va: su CPU no aparece en el maestro ni en los trabajadores.
import os, resource, subprocess, sys
r = subprocess.run(sys.argv[2:]).returncode; u = resource.getrusage(resource.RUSAGE_CHILDREN)
with open(sys.argv[1], 'w') as f: f.write(f'{(u.ru_utime + u.ru_stime) * 1000:.1f}\n')
sys.exit(r)
