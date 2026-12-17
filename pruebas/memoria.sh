#!/bin/bash
# memoria.sh : memoria de cada servidor (suma de todos sus procesos, repartiendo lo compartido) y cuanta esta en paginas de 2 MB
for s in base nativo; do m=$(cat /run/$s.pid); for h in $m $(cat /proc/$m/task/*/children); do cat /proc/$h/smaps_rollup; done | awk -v s=$s '/^Pss:/{p+=$2; n++} /^AnonHuge/{a+=$2} /^ShmemPmd/{if($2>c)c=$2} END{printf "%-7s %d procesos  %.0f MB en total  paginas de 2 MB: codigo %.0f MB, opcache %.0f MB\n", s, n, p/1024, a/1024, c/1024}'; done
