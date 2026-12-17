#!/bin/bash
# completa.sh : regraba, recompila y pasa las pruebas oficiales; despues regraba y recompila los dos sitios.
cp /trabajo/ext/* /obra/ext/; cd /obra/ext; make 2>&1 | grep -E "error:"
bash /trabajo/pruebas/efectos.sh
bash /trabajo/pruebas/oficiales.sh graba /obra/r-graba.txt >/dev/null 2>&1; bash /trabajo/recomp/genera.sh /obra/of.vol /obra/of.so 2>&1 | grep -E "funciones|rror"
bash /trabajo/pruebas/oficiales.sh nativo /obra/r-nativo.txt > /dev/null 2>&1
echo "== grabando"; awk '{print $1}' /obra/r-graba.txt | sort | uniq -c; echo "== nativo"; awk '{print $1}' /obra/r-nativo.txt | sort | uniq -c
echo "nuevos fallos:"; comm -12 <(grep "^PASSED" /obra/r-graba.txt | cut -f2 | sort) <(grep -E "^(FAILED|BORKED)" /obra/r-nativo.txt | cut -f2 | sort)
echo "OFICIALES HECHAS"
bash /trabajo/pruebas/graba-sitios.sh todo | tail -3; bash /trabajo/recomp/genera.sh /obra/web.vol /obra/web.so 2>&1 | grep -E "funciones|rror|real|web.so"
echo "SITIOS HECHOS"
