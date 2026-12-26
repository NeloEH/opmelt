#!/bin/bash
# detecta-sitios.sh [rondas]: pide las rutas de prueba al servidor «nativo» con PHP oficial, la extension y el detector, y deja un informe por sitio en /obra/detecta/.
# Las caches de paginas de Drupal se vacian antes de cada ronda (como compara.py): lo que se mira es construir la pagina, no servirla hecha.
N=${1:-30}; O=/obra/detecta; mkdir -p $O; rm -f $O/sitios.tsv
LIB= NATIVO_EXTRA="-d opmelt.detecta=$O/sitios.tsv" bash /trabajo/docker/sirve.sh nativo > /dev/null 2>&1 || exit 1; sleep 1
for i in $(seq $N); do while read -r l; do set -- $l; [ -n "$2" ] || continue; case $1 in 8601|8603) ;; *) continue;; esac
	[ $1 = 8601 ] && mariadb --skip-ssl -hdb -uroot -plocal drupal -e "truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;"
	curl -s -o /dev/null "http://localhost:$(($1 + 1))$2"; done < /trabajo/pruebas/rutas.txt; done
# la direccion se apunta sin datos: ninguna de estas palabras puede quedar en el archivo
for r in '/usuarios/secreto@example.com' '/user/reset/12/secretoabc' '/x/secretoabcdefghijklmnopqrstuvwxyz' '/a/9f8secreto7e6d5c4b3a2f1e0d9c8b7a' '/?secretosuelto' '/?s=secretovalor&t=secretodos' '/%73ecreto%20x' '/node/987654321'; do curl -s -o /dev/null "http://localhost:8602$r"; done
grep -aqiE 'secreto|%73ecreto|987654321' $O/sitios.tsv && { echo "MAL: quedan datos de la direccion"; grep -aoiE '.{20}(secreto|987654321).{10}' $O/sitios.tsv | head; } || echo "bien: la direccion queda sin datos"
grep -a '^R' $O/sitios.tsv | tail -8 | cut -f4
for p in 8602 8604; do for l in es en; do php /trabajo/detector/informe.php $O/sitios.tsv --$l --ruta=:$p > $O/$p-$l.txt; done; done; ls -la $O
