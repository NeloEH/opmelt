#!/bin/bash
# mide.sh [rapido|fallos|c|m <carpeta>|carga] : dentro del contenedor del VPS (docker compose exec taller bash /trabajo/vps/mide.sh). Las mediciones de la fase VPS, en orden:
#   1. que contadores de hardware se pueden usar (si ninguno, se sigue sin el paso 5)
#   2. biblioteca de 68 funciones (vps/uso-68.txt) en /obra/vps68.so: se rehace si no viene de ese uso-68.txt, esa grabacion y esa extension; se
#      comprueba que tiene exactamente 68 funciones y que enlaza
#   3. igualdad: las 25 rutas iguales que PHP (si no, se para); en administracion, solo las diferencias que tambien da PHP contra PHP
#   4. procesador por peticion: calibracion de los tres servidores (PHP/PHP/PHP) y cuadrado latino P, E, L
#   5. instrucciones, ciclos, caches, TLB y saltos por peticion de P, E y L
#   6. memoria (PSS/USS) y arranque en frio
# «c»: diagnostico E, C (L cargada sin enlazar) y L. Despues: «m <carpeta de la pasada completa>» compara M (la misma biblioteca con -O3) con L en procesador, memoria y arranque; «carga», P, E, L y M
# con varios trabajadores y clientes a la vez (pruebas/carga-variantes.py).
# Los pasos 4-6 no dependen entre si: si uno falla o se pasa de plazo, se apunta y se sigue. Todo queda en /trabajo/vps/resultados-<fecha>-<pid>/:
# texto, crudos .json, MANIFIESTO, binarios.txt (sumas de lo medido), pasos.txt y ESTADO (completa, fallida: <pasos> o interrumpida).
# «rapido»: pocas vueltas, solo para ver que todo funciona (RECORRIDO=1: sin veredictos). «fallos»: provoca a proposito los fallos que el script debe
# detectar (Python que falla dentro de una tuberia, administracion cortada a medias, error inesperado al probar contadores, un proceso que ignora
# TERM al pasarse de plazo); ESTADO debe acabar en «fallida: contadores igualdad igualdad-cortada tuberia terco»
# (igualdad-cortada: administracion se corta a medias pero sale con 0; debe pararlo la cuenta de paginas).
set -u -o pipefail
cd /trabajo/pruebas
O=/trabajo/vps/resultados-$(date +%Y%m%d-%H%M%S)-$$; mkdir -p "$O"; export O
echo interrumpida > "$O/ESTADO"; exec > >(tee "$O/mide.log") 2>&1
if [ "${1:-}" = rapido ]; then export RC=3 RL=3 NV=2 NC=2 RM=1 RA=1 REC=RECORRIDO=1; else export RC=9 RL=18 NV=8 NC=10 RM=4 RA=8 REC=RECORRIDO=0; fi
export B=/obra/vps68.so U=/trabajo/vps/uso-68.txt X="-d opcache.jit=disable -d zend_extension=/obra/ext/modules/opmelt.so"
# «m»: M (la misma biblioteca compilada con NATIVO_CFLAGS=-O3, en /obra/vps68-o3.so) frente a L (/obra/vps68.so): procesador (E L M), memoria y arranque
if [ "${1:-}" = m ]; then   # mide.sh m <carpeta de la pasada completa>: L debe ser exactamente la biblioteca que se midio alli
	P=${2:-}; [ -f "$P/binarios.txt" ] && [ "$(cat "$P/ESTADO")" = completa ] || { echo "uso: mide.sh m <carpeta de una pasada completa>"; exit 1; }; export P L1=$B B=/obra/vps68-o3.so NATIVO_CFLAGS=-O3; fi
# «carga»: despues de «m» (usa sus dos bibliotecas): P, E, L y M bajo carga con 1, 2 y 4 trabajadores (pruebas/carga-variantes.py)
[ "${1:-}" = carga ] && export L1=$B B=/obra/vps68-o3.so
FALLOS=""; TP=""
para() { [ -n "$TP" ] || return 0; kill -TERM -- -"$TP" 2>/dev/null; for k in $(seq 20); do kill -0 -- -"$TP" 2>/dev/null || return 0; sleep .5; done; kill -KILL -- -"$TP" 2>/dev/null; }
fin() { s=$?; trap - INT TERM; para
	LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1 || true
	if [ $s -eq 130 ]; then echo interrumpida > "$O/ESTADO"; elif [ -n "$FALLOS" ]; then echo "fallida:$FALLOS" > "$O/ESTADO"; elif [ $s -ne 0 ]; then echo "fallida: salida $s" > "$O/ESTADO"; else echo completa > "$O/ESTADO"; fi
	echo "== fin: $O ($(cat "$O/ESTADO"))"; }
trap fin EXIT; trap 'exit 130' INT TERM
paso() {   # paso <nombre> <plazo> <funcion>: la ejecuta con plazo (timeout mata a todo su grupo de procesos), apunta el resultado y devuelve su codigo
	echo "== $1"; local t=$(date +%s) s; timeout --kill-after=30s "$2" bash -o pipefail -c "$3" & TP=$!; wait $TP; s=$?; para; TP=""   # para: lo que quede de su grupo (un nieto que ignora TERM sobrevive a timeout)
	echo "$1: $([ $s -eq 0 ] && echo bien || { [ $s -eq 124 ] && echo "PLAZO ($2)" || echo "FALLO ($s)"; }) en $(( $(date +%s) - t )) s" | tee -a "$O/pasos.txt"
	[ $s -eq 0 ] || FALLOS="$FALLOS $1"; return $s; }   # 124: plazo (TERM); 137: no termino con TERM y se mato con KILL

maquina() { uname -r; nproc; grep -m1 "model name" /proc/cpuinfo; php -v | head -1; echo "perf_event_paranoid $(cat /proc/sys/kernel/perf_event_paranoid)"
	cp /trabajo/vps/MANIFIESTO "$O/" 2>/dev/null && head -3 "$O/MANIFIESTO" || echo "sin MANIFIESTO (no viene de empaqueta.sh)"
	cp /trabajo/pruebas/web/_*.php /sitio/drupal/web/; }
contadores() { python3 contadores.py 0 0 PRUEBA=1 | tee "$O/pmu.txt"; s=$?   # 3 = ningun grupo disponible: no es un fallo; cualquier otro, si
	[ $s -eq 0 ] || [ $s -eq 3 ] || return $s; tail -1 "$O/pmu.txt" | grep -q "^GRUPOS=" || { echo "la prueba de contadores no dio su linea GRUPOS="; return 1; }; }
biblioteca() { [ -s /obra/web.vol ] || bash /trabajo/pruebas/graba-sitios.sh
	# procedencia: uso, grabacion, extension, generador, opciones de compilacion y herramientas; cada parte se calcula y se comprueba por separado
	suma() { local h; h=$("$@" | sha256sum) || return 1; h=${h:0:64}; [ ${#h} = 64 ] || return 1; echo "$h"; }
	o=""; for parte in "cat $U" "cat /obra/web.vol" "cat /obra/ext/modules/opmelt.so" "cat /trabajo/recomp/genera-pgo.sh /trabajo/recomp/rt.c /trabajo/recomp/rt.h /trabajo/recomp/Cargo.toml /trabajo/recomp/src/*.rs" \
		"echo NATIVO_CFLAGS=${NATIVO_CFLAGS-} SEGUIDAS=${SEGUIDAS-} TROZO=${TROZO-}" "gcc --version" "rustc --version"; do
		h=$(suma bash -o pipefail -c "$parte") || { echo "no se pudo calcular la procedencia ($parte)"; return 1; }; o="$o $h"; done
	if [ ! -f "$B" ] || [ "$(cat "$B.origen" 2>/dev/null)" != "$o" ]; then rm -f "$B" "$B.origen"; bash /trabajo/recomp/genera-pgo.sh /obra/web.vol "$B" "$U" 800 || return 1; echo "$o" > "$B.origen"; fi
	LIB=$B HIJOS=1 bash /trabajo/docker/sirve.sh nativo || return 1; sleep 1; for r in / /user/login; do curl -s -o /dev/null localhost:8602$r; done
	curl -s localhost:8602/_info.php > "$O/biblioteca.txt"; grep -E '"(funciones_en_biblioteca|enlazadas)"' "$O/biblioteca.txt"
	grep -q '"funciones_en_biblioteca": 68,' "$O/biblioteca.txt" || { echo "la biblioteca no tiene 68 funciones"; return 1; }
	grep -q '"enlazadas": [1-9]' "$O/biblioteca.txt" || { echo "la biblioteca no enlaza: las versiones de los sitios no son las medidas"; return 1; }; }
igualdad() { LIB=$B bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1 || return 1; sleep 1
	n=$(grep -c . rutas.txt); na=$(python3 -c "import re; s = open('compara-admin.py').read(); print(sum(len(re.search(x + r\" = '([^']*)'\", s)[1].split()) for x in ('RD', 'RW')))")
	completa() { [ "$(grep -c -E '^(IGUAL|DISTINTA)' "$1")" = "$2" ] && grep -q "^distintas: " "$1" || { echo "$1: no se comprobaron las $2 paginas"; return 1; }; }
	python3 compara.py rutas.txt > "$O/igualdad.txt" || { echo "compara.py fallo"; return 1; }; grep -E "^(DISTINTA|distintas)" "$O/igualdad.txt"; completa "$O/igualdad.txt" $n || return 1
	grep -q "^distintas: 0" "$O/igualdad.txt" || { echo "hay rutas con salida distinta de PHP"; return 1; }
	# administracion: algunas paginas cambian solas (contrasena al azar, borrador, tiempos); se aceptan solo las que tambien cambian de PHP a PHP
	python3 compara-admin.py > "$O/igualdad-admin.txt" || { echo "compara-admin.py fallo"; return 1; }; completa "$O/igualdad-admin.txt" $na || return 1; d() { grep "^DISTINTA" "$1" | awk '{print $NF}' | sort -u; }; d "$O/igualdad-admin.txt" > "$O/admin-opmelt.txt"
	nuevas=$(cat "$O/admin-opmelt.txt")
	for k in 1 2; do [ -z "$nuevas" ] && break
		NATIVO_OPC="-d opcache.jit=disable" LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1 || return 1; sleep 1
		python3 compara-admin.py > "$O/igualdad-admin-php-$k.txt" || { echo "compara-admin.py (PHP contra PHP) fallo"; return 1; }; completa "$O/igualdad-admin-php-$k.txt" $na || return 1; d "$O/igualdad-admin-php-$k.txt" > "$O/admin-php-$k.txt"
		nuevas=$(comm -13 <(cat "$O"/admin-php-*.txt | sort -u) "$O/admin-opmelt.txt"); done
	grep distintas "$O/igualdad-admin.txt"; [ -z "$nuevas" ] || { echo "en administracion difieren paginas que de PHP a PHP no: $nuevas"; return 1; }
	echo "en administracion, las diferencias son las mismas que de PHP a PHP"; }
cpu() { python3 rota.py $RC $NV CALIBRA=1 LIB=$B $REC GUARDA=$O/rota-calibra.json | grep -v "^reinicio" | tee "$O/rota-calibra.txt" &&
	python3 rota.py $RL $NV LIB=$B $REC GUARDA=$O/rota-latino.json | grep -v "^reinicio" | tee "$O/rota-latino.txt"; }
hardware() { python3 contadores.py $RL $NC LIB=$B $REC "$(tail -1 "$O/pmu.txt")" GUARDA=$O/contadores.json | grep -v "^reinicio" | tee "$O/contadores.txt"; }
memoria() { python3 memoria.py $RM 10 vps68 "JIT_OPC=$X" GUARDA=$O/memoria.json | grep -v "^reinicio" | tee "$O/memoria.txt" &&
	python3 arranque.py $RA "JIT_OPC=$X" GUARDA=$O/arranque.json | grep -v "^reinicio" | tee "$O/arranque.txt"; }
binarios() { sha256sum /obra/ext/modules/opmelt.so "$B" ${L1:+"$L1"} "$U" /obra/web.vol "$(command -v php-fpm)" /trabajo/docker/sirve.sh > "$O/binarios.txt" || return 1; echo "origen de $B: $(cat "$B.origen")" >> "$O/binarios.txt"; [ -z "${L1:-}" ] || echo "origen de $L1: $(cat "$L1.origen")" >> "$O/binarios.txt"; }
comprueba_l() {   # sin reconstruir: misma suma y misma procedencia que en la pasada completa, y carga con 68 funciones que enlazan
	[ "$(sha256sum "$L1")" = "$(grep "  $L1\$" "$P/binarios.txt")" ] || { echo "$L1 no es la biblioteca medida en $P"; return 1; }
	[ "origen de $L1: $(cat "$L1.origen")" = "$(grep "^origen de $L1:" "$P/binarios.txt")" ] || { echo "$L1 no tiene la procedencia de $P"; return 1; }
	echo "$L1 = la medida en $P"; LIB=$L1 HIJOS=1 bash /trabajo/docker/sirve.sh nativo || return 1; sleep 1; for r in / /user/login; do curl -s -o /dev/null localhost:8602$r; done
	curl -s localhost:8602/_info.php > "$O/biblioteca-l.txt"; grep -E '"(funciones_en_biblioteca|enlazadas)"' "$O/biblioteca-l.txt"
	grep -q '"funciones_en_biblioteca": 68,' "$O/biblioteca-l.txt" && grep -q '"enlazadas": [1-9]' "$O/biblioteca-l.txt" || { echo "L no carga o no enlaza"; return 1; }; }
cpu_c() { python3 rota.py $RL $NV "VARIANTES=E C L" LIB=$B $REC GUARDA=$O/rota-c.json | grep -v "^reinicio" | tee "$O/rota-c.txt"; }
cpu_m() { python3 rota.py $RL $NV "VARIANTES=E L M" LIB=$L1 LIB2=$B $REC GUARDA=$O/rota-m.json | grep -v "^reinicio" | tee "$O/rota-m.txt"; }
alterna() { for k in 1 2 3 4; do if [ $((k % 2)) = 1 ]; then o="vps68 vps68-o3"; else o="vps68-o3 vps68"; fi; for b in $o; do echo "$1 $b tanda $k"; case $1 in memoria) a="2 10 $b";; arranque) a="2 BIB=$b";; esac; python3 "$1.py" $a "JIT_OPC=$X" GUARDA=$O/$1-$b-$k.json > "$O/$1-$b-$k.txt" || return 1; done; done; python3 /trabajo/vps/compara-m.py "$O" "$1" | tee "$O/$1-m.txt"; }
export -f maquina contadores biblioteca igualdad cpu hardware memoria binarios comprueba_l cpu_c cpu_m alterna

if [ "${1:-}" = fallos ]; then   # cada uno de estos pasos debe salir como FALLO o PLAZO
	python3() { case "$1" in contadores.py) echo "Traceback: fallo inventado" >&2; return 1;; compara-admin.py) echo "IGUAL    200 200 1 1 /admin"; return ${ADMIN_SALE:-1};; *) command python3 "$@";; esac; }
	tuberia() { python3 -c "import sys; sys.exit(2)" | tee /dev/null; }
	terco() { bash -c 'trap "" TERM; sleep 600' ; }
	export -f python3 tuberia terco
	paso contadores 5m contadores; paso igualdad 10m igualdad; ADMIN_SALE=0 paso igualdad-cortada 10m igualdad; paso tuberia 1m tuberia; paso terco 3s terco
	exit 0
fi

if [ "${1:-}" = c ]; then   # diagnostico: E, C (L cargada sin enlazar, NATIVO_ENLAZA=no) y L; recompila la extension (trae el interruptor) y con ella L
	paso extension 10m 'cp /trabajo/ext/* /obra/ext/ && cd /obra/ext && { grep -qs opmelt.la Makefile || { phpize && ./configure; } > /dev/null; } && make > /dev/null && sha256sum modules/opmelt.so'  || exit 1
	paso maquina 2m maquina
	paso biblioteca 2h biblioteca || exit 1
	paso igualdad 1h igualdad || exit 1
	paso binarios 5m binarios
	paso cpu-c 8h cpu_c
	exit 0
fi
if [ "${1:-}" = carga ]; then
	paso maquina 2m maquina
	paso binarios 5m binarios
	paso carga 4h 'python3 carga-variantes.py 6 20 LIB=$L1 LIB2=$B GUARDA=$O/carga.json | grep -v "^ronda" | tee "$O/carga.txt"'
	exit 0
fi
if [ "${1:-}" = m ]; then   # L ya medida en la pasada completa: se comprueba que es la misma, se hace M y se comparan
	paso maquina 2m maquina
	paso biblioteca-l 10m comprueba_l || exit 1
	paso biblioteca 2h biblioteca || exit 1
	paso igualdad 1h igualdad || exit 1
	paso binarios 5m binarios
	paso cpu-m 8h cpu_m
	paso memoria-m 2h 'alterna memoria'
	paso arranque-m 2h 'alterna arranque'
	exit 0
fi
paso maquina 2m maquina
paso contadores 5m contadores
paso biblioteca 2h biblioteca || exit 1
paso igualdad 1h igualdad || exit 1
paso binarios 5m binarios
paso cpu 8h cpu
if grep -q "^GRUPOS=." "$O/pmu.txt" 2>/dev/null; then paso hardware 8h hardware; else echo "== sin contadores de hardware: se salta el paso 5" | tee -a "$O/pasos.txt"; fi
paso memoria 2h memoria
