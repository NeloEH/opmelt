#!/bin/bash
# graba-sitios.sh [todo]: graba lo que usan las paginas; con «todo», ademas todos los PHP de los dos sitios.
rm -f /obra/web.vol; bash /trabajo/docker/sirve.sh graba 2>/dev/null; sleep 1
while read p r; do curl -s -o /dev/null "localhost:$((p+1))$r"; done < /trabajo/pruebas/rutas.txt
python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt | grep -v IGUAL; python3 /trabajo/pruebas/compara-admin.py | grep -E "DIST|dist"
[ "$1" = todo ] && { curl -s "localhost:8602/_todo.php?d=/sitio/drupal"; curl -s "localhost:8604/_todo.php?d=/sitio/wp"; }
grep -c ^F /obra/web.vol
