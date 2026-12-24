#!/bin/bash
# poca-memoria.sh, dentro del contenedor en el VPS, despues de vps/paginas-partes.sh: las paginas de 2 MB en frio, con la memoria normal (SIN_LIMITE=1) y con
# el contenedor limitado desde fuera (cadena9.sh, docker update --memory). Con poca memoria, MADV_COLLAPSE tiene que liberar memoria antes de juntar un
# bloque de 2 MB, y lo hace con el bloqueo de opcache tomado. Hipotesis y criterios fijados antes de medir (23-12-2026):
#   Limite: lo que usan anon + file + kernel al empezar (con la cache de archivos), mas 16 MB, para que cada pasada tenga que sacar archivos de la cache
#   (con anon + shmem + kernel + 256 MB, 23-12, la presion llego al reiniciar y al comparar, no en las pasadas).
#   3 parejas P / Eg alternadas (PHP-FPM oficial; Eg: la extension con paginas de 2 MB). En cada arranque, con opcache vacio y las caches
#   de Drupal vaciadas, una pasada por las 25 rutas en el servidor nativo con 4 peticiones a la vez (pruebas/pasada.py: tiempo total y de cada peticion; se
#   guardan las respuestas). Despues, esas mismas respuestas se comparan con las del PHP oficial (compara.py con COMPARA_GUARDADO, y el codigo esperado).
#   Siempre (si no, la prueba falla): en P y en Eg, las 25 respuestas de cada pasada iguales a las del PHP oficial, ninguna 5xx ni sin respuesta, los mismos
#   trabajadores antes y despues, y el servidor con la variante pedida.
#   Criterios: ningun proceso muerto por falta de memoria (oom_kill sin cambiar desde antes de poner el limite: OOM0 lo da cadena9.sh); con Eg, mediana del
#   tiempo total <= 1,10 x la de P y mediana de la peticion mas lenta <= 1,25 x la de P (se informa ademas cada pareja y la peor).
#   Con la memoria normal, Eg tiene que tener de verdad el codigo y parte de opcache en paginas de 2 MB (bytes > 0 al final de cada pasada).
#   Con el limite, la presion tiene que verse (pgscan o el «max» de memory.events suben en cada pasada); si no, la prueba queda SIN CONCLUIR. Se separan
#   dos casos validos: Eg con paginas de 2 MB (bytes de opcache > 0 y ningun colapso fallido durante la pasada) y Eg que sigue bien cuando el nucleo
#   rechaza colapsos por falta de memoria (alguno durante la pasada). Cada pasada de Eg tiene que demostrar uno de los dos; si no, NO cumple. Lo que ya
#   incumple cuenta antes que la falta de presion. Se informan los colapsos hechos y fallidos de todo el servidor durante la pasada (y los fallidos por falta
#   de memoria: ENOMEM, EAGAIN, EBUSY) y lo que tardo la llamada mas lenta desde el arranque (con el bloqueo de opcache tomado; no la espera de las otras).
#   Con el limite, se comprueba que memory.max es el que pidio cadena9.sh (/trabajo/limite.txt) y memory.swap.max 0.
# Salida: 0 cumple, 2 no cumple, 3 sin concluir; otra, la prueba fallo (ESTADO lo dice).
set -e -o pipefail
cd /trabajo/pruebas; N=$([ "$SIN_LIMITE" = 1 ] && echo normal || echo poca); O=/trabajo/vps/resultados-$N-$(date +%Y%m%d-%H%M%S); mkdir -p $O; exec > >(tee $O/mide.log) 2>&1
echo "inicio $(date)"; uname -r; L=$(cat /sys/fs/cgroup/memory.max); echo "limite $L"; G8=8589934592
if [ "$SIN_LIMITE" = 1 ]; then [ "$L" = max ] || [ "$L" -ge $G8 ] || { echo "SIN_LIMITE=1, pero el contenedor tiene un limite de menos de 8 GB"; exit 1; }
else [ "$L" != max ] && [ "$L" -lt $G8 ] || { echo "el contenedor no tiene un limite de memoria bajo (menos de 8 GB)"; exit 1; }
	q=$(awk '/^limite / {print $2 * 1048576}' /trabajo/limite.txt 2>/dev/null); [ "$L" = "$q" ] || { echo "memory.max $L no es el limite que pidio cadena9.sh ($q)"; exit 1; }
	[ "$(cat /sys/fs/cgroup/memory.swap.max)" = 0 ] || { echo "memory.swap.max no es 0: $(cat /sys/fs/cgroup/memory.swap.max)"; exit 1; }; echo "limite comprobado: memory.max $L, memory.swap.max 0"; fi
ev() { awk -v k=$1 '$1 == k {print $2}' /sys/fs/cgroup/memory.events; }; es() { awk -v k=$1 '$1 == k {print $2}' /sys/fs/cgroup/memory.stat; }
psi() { awk '/^some/ {sub("total=", "", $5); print $5}' /sys/fs/cgroup/memory.pressure 2>/dev/null | grep . || echo 0; }
o0=${OOM0:-$(ev oom_kill)}; echo "oom_kill antes del limite: $o0; ahora: $(ev oom_kill)"
grep -E "^(anon|file|shmem|kernel) " /sys/fs/cgroup/memory.stat; cat /sys/fs/cgroup/memory.events
grep -q colapsos_sin_memoria /obra/ext/modules/opmelt.so || { echo "la extension de /obra/ext no es la de ext/ (sin colapsos_sin_memoria): compilarla antes, sin limite"; exit 1; }
B=/obra/ext/modules/opmelt.so; F=$(command -v php-fpm); OPC="-d opcache.jit=disable"; A="$OPC -d zend_extension=$B"; sha256sum $B $F | tee $O/binarios.txt
DB() { mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; }
hijos() { ps --ppid $(cat /run/nativo.pid) -o pid= | sort | tr -d ' \n'; }
info() {   # bytes del codigo y de opcache en paginas de 2 MB, colapsos hechos y fallidos, us del mas lento y total, ultimo errno; falla si no es la variante pedida
	curl -s localhost:8602/_info.php | python3 -c '
import json, sys; s = sys.stdin.read(); i = json.loads(s.rsplit("}[", 1)[0] + "}" if s.startswith("{") else s.rsplit("[", 1)[0]); e = sys.argv[1]
if i is None: print("- - - - - - -"); sys.exit(e != "P")
print(" ".join(str(i.get(k, -1)) for k in ("texto_php_bytes_en_2m", "opcache_bytes_en_2m", "colapsos_hechos", "colapsos_fallidos", "colapso_us_max", "colapso_us_total", "colapsos_sin_memoria")))
sys.exit(e != "Eg" or i["paginas_pedidas"].split()[0] != "NATIVO_PAGINAS=2m")   # lo pedido; lo que se logro lo dicen los bytes' $1; }
# Con el limite, antes de cada pasada un proceso de relleno ocupa (con memoria anonima, que sin swap no se puede sacar) todo lo libre menos HOLGURA MB (48);
# la pasada llena opcache y los trabajadores (unos 70 MB), y tiene que sacar archivos de la cache. Sin esto, cada reinicio libera el opcache de los tres
# servidores y la pasada cabe sin presion (23-12: con +256 MB y con +16 MB sobre lo usado, ninguna pasada tuvo presion). Igual para P y Eg; el relleno se va
# antes de comparar.
LMB=0; PL=
lastre() { [ "$SIN_LIMITE" = 1 ] && return; local c=$(cat /sys/fs/cgroup/memory.current); LMB=$(( (L - c) / 1048576 - ${HOLGURA:-48} )); [ $LMB -gt 0 ] || { LMB=0; return; }
	rm -f /obra/lastre.ok; python3 -c 'import sys, time; n = int(sys.argv[1]) << 20; b = bytearray(n)
for i in range(0, n, 4096): b[i] = 1
open("/obra/lastre.ok", "w").write("1"); time.sleep(600)' $LMB & PL=$!
	for i in $(seq 300); do [ -f /obra/lastre.ok ] && return; kill -0 $PL 2>/dev/null || { echo "el relleno murio"; exit 1; }; sleep 0.1; done; echo "el relleno no termino"; exit 1; }
suelta() { [ -n "$PL" ] || return 0; kill $PL; wait $PL 2>/dev/null || true; PL=; }   # wait da 143 (SIGTERM): no es un fallo
for k in 1 2 3; do for v in $([ $((k % 2)) = 1 ] && echo P Eg || echo Eg P); do
	[ $v = Eg ] && o="$A -d opmelt.paginas=2m" || o="$OPC"
	LIB= NATIVO_OPC="$o" bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1; sleep 2; [ "$(readlink -f /proc/$(cat /run/nativo.pid)/exe)" = "$(readlink -f $F)" ] || { echo "el servidor nativo no usa el PHP oficial"; exit 1; }
	DB; x0=$(info $v) || { echo "$k $v: el servidor no tiene la variante pedida ($x0)"; exit 1; }; antes=$(hijos); lastre; a="$(es pgscan) $(ev max) $(psi)"
	r=$(python3 pasada.py rutas.txt $O/pasada-$k-$v) || { echo "$k $v: alguna respuesta 5xx o sin respuesta"; cat $O/pasada-$k-$v/tiempos.txt; exit 1; }
	d="$(es pgscan) $(ev max) $(psi)"; suelta; [ "$(hijos)" = "$antes" ] || { echo "$k $v: los trabajadores cambiaron durante la pasada"; exit 1; }
	x=$(info $v) || { echo "$k $v: el servidor no tiene la variante pedida ($x)"; exit 1; }
	COMPARA_GUARDADO=$O/pasada-$k-$v python3 compara.py rutas.txt > $O/igualdad-$k-$v.txt || { echo "$k $v: respuestas de la pasada distintas de las del PHP oficial"; grep DISTINTA $O/igualdad-$k-$v.txt; exit 1; }
	echo "$k $v $r $(echo $a $d | awk '{print $4 - $1, $5 - $2, $6 - $3}') $(ev oom_kill) $x $(echo $x0 $x | awk '$1 == "-" {print "- - -"; next} {print $10 - $3, $11 - $4, $14 - $7}') $LMB"
done; done | tee $O/pasadas.txt
grep -E "^(anon|file|shmem|kernel) " /sys/fs/cgroup/memory.stat; cat /sys/fs/cgroup/memory.events
LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1 || true
set +e
python3 - $O/pasadas.txt $o0 $(ev oom_kill) $N <<'EOF' | tee $O/criterios.txt
import statistics as st, sys
d = {}; par = {}
for l in open(sys.argv[1]):
    x = l.split(); k, v = x[0], x[1]; tot, mx = float(x[2]), float(x[3]); scan, emax, psi = int(x[5]), int(x[6]), int(x[7])
    g = [int(y) if y != '-' else None for y in x[9:19]]   # texto, opcache, hechos, fallidos, us max desde el arranque, us total, sin memoria; hechos, fallidos y sin memoria durante la pasada
    d.setdefault(v, []).append((tot, mx, scan, emax, psi, g)); par.setdefault(k, {})[v] = (tot, mx)
m = lambda v, j: st.median(x[j] for x in d[v])
print(f'pasada en frio, 25 rutas con 4 a la vez (medianas): P {m("P", 0):.2f} s y la mas lenta {m("P", 1):.2f} s; Eg {m("Eg", 0):.2f} s y {m("Eg", 1):.2f} s; Eg/P {m("Eg", 0) / m("P", 0):.3f} y {m("Eg", 1) / m("P", 1):.3f}')
rp = {k: (p['Eg'][0] / p['P'][0], p['Eg'][1] / p['P'][1]) for k, p in sorted(par.items())}
print('cada pareja, Eg/P en total y en la mas lenta: ' + '; '.join(f'{k}: {a:.3f} y {b:.3f}' for k, (a, b) in rp.items()) + f'; la peor: {max(a for a, b in rp.values()):.3f} y {max(b for a, b in rp.values()):.3f}')
print('relleno antes de cada pasada (MB): ' + ', '.join(f'{l.split()[0]} {l.split()[1]} {l.split()[19]}' for l in open(sys.argv[1]) if len(l.split()) > 19))
print('presion en cada pasada (pgscan, memory.events max, PSI some en us): ' + '; '.join(f'{v}: ' + ', '.join(f'{x[2]} {x[3]} {x[4]}' for x in d[v]) for v in d))
print('Eg en cada pasada (bytes del codigo y de opcache en 2 MB; colapsos hechos, fallidos y fallidos por falta de memoria durante la pasada; us de la llamada mas lenta desde el arranque): ' + '; '.join(f'{g[0]} {g[1]}; {g[7]} {g[8]} {g[9]}; {g[4]}' for *_, g in d['Eg']))
oom = sys.argv[2] == sys.argv[3]; tiempo = m('Eg', 0) <= 1.1 * m('P', 0) and m('Eg', 1) <= 1.25 * m('P', 1)
grandes = all(g[0] > 0 and g[1] > 0 for *_, g in d['Eg'])
# con el limite, cada pasada de Eg tiene que demostrar uno de los dos casos: paginas de 2 MB (texto y opcache) sin fallos por falta de memoria, o fallos por falta de memoria durante ella
casos = ['grandes' if g[9] == 0 and g[0] > 0 and g[1] > 0 else 'rechazos' if g[9] > 0 else 'ninguno' for *_, g in d['Eg']]
regla = f'Eg <= 1,10 x P en total y <= 1,25 x P en la mas lenta: {"si" if tiempo else "NO"}; oom_kill {sys.argv[2]} -> {sys.argv[3]}; respuestas iguales, sin 5xx y los mismos trabajadores, comprobado en cada pasada'
if sys.argv[4] == 'normal':
    ok = tiempo and oom and grandes
    print('memoria normal: ' + ('cumple' if ok else 'NO cumple') + f' ({regla}; paginas de 2 MB de verdad en cada pasada: {"si" if grandes else "NO"})'); sys.exit(0 if ok else 2)
caso = 'cada pasada de Eg: ' + ', '.join(casos) + ' (grandes: paginas de 2 MB sin fallos por falta de memoria; rechazos: el nucleo nego colapsos por falta de memoria y Eg siguio)'
if not (tiempo and oom) or 'ninguno' in casos: print(f'poca memoria: NO cumple ({regla}; {caso})'); sys.exit(2)   # lo que ya incumple, antes que la falta de presion
if not all(x[2] > 0 or x[3] > 0 for v in d for x in d[v]): print(f'poca memoria: SIN CONCLUIR (no se vio presion en todas las pasadas; {regla}; {caso})'); sys.exit(3)
print(f'poca memoria: cumple ({regla}; {caso})'); sys.exit(0)
EOF
s=${PIPESTATUS[0]}; echo "fin $(date)"; echo "completa: $(case $s in 0) echo cumple;; 2) echo no cumple;; 3) echo sin concluir;; *) echo "fallo del resumen ($s)";; esac)" > $O/ESTADO; exit $s
