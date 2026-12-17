#!/bin/bash
# todo.sh [todo] : de cero a los cuatro servidores abiertos. Con «todo» convierte todos los PHP de los dos sitios; sin el, solo lo que usan las paginas de prueba.
set -e
bash /trabajo/docker/instala.sh
bash /trabajo/pruebas/graba-sitios.sh $1 || true
bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web.so
bash /trabajo/docker/sirve.sh nativo; sleep 2
python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt
