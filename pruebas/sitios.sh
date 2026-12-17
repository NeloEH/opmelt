bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web.so 2>&1 | tail -20
: > /obra/falta.txt; : > /obra/fpm-nativo.log; bash /trabajo/docker/sirve.sh nativo 2>/dev/null; sleep 1
python3 /trabajo/pruebas/compara.py /trabajo/pruebas/rutas.txt; python3 /trabajo/pruebas/compara-admin.py | grep -vE "^IGUAL" | cut -c1-200; curl -s localhost:8602/_info.php; sort -u /obra/falta.txt | head -5; grep -iE "signal|segf|fatal" /obra/fpm-nativo.log | tail -3 | cut -c1-400
