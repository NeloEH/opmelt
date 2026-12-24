#!/bin/bash
# paginas-partes.sh, dentro del contenedor en el VPS (tras vps/prepara.sh): de donde sale el ahorro de las paginas de 2 MB con el PHP-FPM oficial, cuanto
# cuesta cada parte, y como van al arrancar y con varios pools; tambien el pico de memoria con los ajustes leidos sin registrarlos como entradas INI. La
# prueba con poca memoria va aparte (vps/poca-memoria.sh): el limite lo pone docker desde fuera. Hipotesis y criterios fijados antes de medir (23-12-2026):
#   1. Pico de memoria de PHP por peticion (memoria-paginas.py, P E Eg, 10 peticiones, las 6 paginas): mediana de Eg <= P en cada pagina. Antes de este
#      cambio, WordPress subia 5,7 KB: guarda ini_get_all() y cada una de las 12 entradas INI le sumaba unos 490 bytes.
#   2. Partes (rota.py, 18 x 8; WordPress 4 paginas y Drupal 2; dos tandas por sitio, P Eg Et y P Eg Eo): Et, solo el codigo de PHP en paginas
#      de 2 MB; Eo, solo la memoria de opcache. Hipotesis: Drupal Eo/P 0,955-0,97 y Et/P 0,98-0,995; WordPress, las dos 0,975-0,99. Cada tanda mide tambien
#      Eg/P, y rota.py da que parte del ahorro de Eg conserva la parte (con su intervalo, remuestreando los mismos reinicios).
#   3. PSS de un solo servidor (los otros dos parados, para que nadie mas comparta el ejecutable de PHP): P, Et, Eo y Eg en 4 ordenes (cada una pasa una vez
#      por cada puesto); PSS y SwapPss. Se informa.
#   Egla de decision: una parte sola se recomienda como opcion barata si, en WordPress y en Drupal, su extremo superior frente a P < 0,99 y conserva al menos
#   el 75 % del ahorro de Eg de su tanda, y si cuesta como mucho la mitad del PSS (mas SwapPss) que cuesta Eg.
#   4. Arranque (solo el servidor nativo, arrancado aqui; 10 arranques por sitio y variante, P y Eg alternados en cada sitio): tiempo hasta que php-fpm -D
#      vuelve (el maestro listo; los trabajadores los crea despues) y hasta que estan los 4 trabajadores, CPU del proceso que lo arranca, primera pagina con opcache vacio (cada sitio desde su propio arranque; Drupal con la cache
#      vaciada) y CPU de maestro y trabajadores despues. Se informa (medianas, minimo y maximo); se marca si Eg pasa a P en mas de 20 ms de CPU al arrancar,
#      en mas de 50 ms en tener los 4 trabajadores o en mas de un 10 % en la primera pagina.
#   5. Tres pools en un maestro (4 trabajadores cada uno; las 6 paginas 10 veces por pool), P y Eg, 3 parejas: PSS del maestro y los 12 trabajadores.
#      Hipotesis: Eg - P como con un pool (por maestro, no por pool). Antes, las 25 rutas de cada pool iguales a las de PHP. Se informa.
#   6. Tres maestros independientes (los tres servidores con la misma variante), P y Eg, 3 parejas: PSS de los tres grupos. Hipotesis: cerca de 3 veces lo
#      de un servidor (cada maestro tiene su copia del codigo y su opcache). Se informa.
# Antes de medir: con Eg, Et y Eo, las 25 rutas iguales a las de PHP (codigo, destino sin seguir la redireccion y cuerpo; compara.py); con Eg, las 6
# paginas medidas y las redirecciones.
set -e -o pipefail
cd /trabajo/pruebas; O=/trabajo/vps/resultados-partes-$(date +%Y%m%d-%H%M%S); mkdir -p $O; exec > >(tee $O/mide.log) 2>&1
echo "inicio $(date)"; nproc; cat /sys/kernel/mm/transparent_hugepage/enabled /sys/kernel/mm/transparent_hugepage/shmem_enabled /sys/kernel/mm/transparent_hugepage/defrag
mkdir -p /obra/ext && cp /trabajo/ext/* /obra/ext/ && cd /obra/ext && { grep -qs opmelt.la Makefile || { phpize && ./configure; } > /dev/null; } && make > /dev/null
B=/obra/ext/modules/opmelt.so; F=$(command -v php-fpm); sha256sum $B $F | tee $O/binarios.txt
cd /trabajo/pruebas
OPC="-d opcache.jit=disable"; A="$OPC -d zend_extension=$B"
W="W/ W/?paged=3 W/category/viajes/ W/tejido-tejido-montana-mercado-ciudad-2/"
DB() { mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; }
sirve() { LIB= NATIVO_OPC="$1" bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1; sleep 2; [ "$(readlink -f /proc/$(cat /run/nativo.pid)/exe)" = "$(readlink -f $F)" ] || { echo "el servidor nativo no usa el PHP oficial"; exit 1; }; }
solo() { sirve "$1"; kill $(cat /run/base.pid) $(cat /run/jit.pid); sleep 1; }   # solo el servidor nativo: nadie mas comparte el ejecutable de PHP
# info <puerto> <esperado>: las paginas que dice opmelt_info() en ese servidor; «-» sin la extension. Con 2m en una parte, sus bytes en 2 MB > 0.
info() { curl -s localhost:$1/_info.php | python3 -c '
import json, sys; s = sys.stdin.read(); i = json.loads(s.rsplit("}[", 1)[0] + "}" if s.startswith("{") else s.rsplit("[", 1)[0]); e = sys.argv[1]
if i is None: print("-"); sys.exit(e != "-")
p = i["paginas"].replace("opcache=alineada", "opcache=normal"); print(i["paginas"], i["texto_php_bytes_en_2m"], i["opcache_bytes_en_2m"], i["fallos_colapso"])
sys.exit(not (p == e and (i["texto_php_bytes_en_2m"] > 0) == ("texto=2m" in e) and (i["opcache_bytes_en_2m"] > 0) == ("opcache=2m" in e)))' "$2" || { echo "paginas distintas de $2 en $1"; exit 1; }; }
pide() { c=$(curl -s -o /dev/null -w '%{http_code}' "$1"); [ "$c" = 200 ] || { echo "$1 dio $c"; exit 1; }; }
paginas() { for u in / "/?paged=3" /category/viajes/ /tejido-tejido-montana-mercado-ciudad-2/; do pide localhost:$2$u; done; DB; for u in / /user/login; do pide localhost:$1$u; done; }   # paginas <drupal> <wordpress>
grupo() { m=$(cat $1); for h in $m $(ps --ppid $m -o pid=); do awk -v h=$h '/^Pss:/ {p=$2} /^SwapPss:/ {s=$2} END {print h, p, s}' /proc/$h/smaps_rollup; done; }
cpu() { m=$(cat $1); python3 -c 'import os, sys; print(round(sum(sum(map(int, open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[11:13])) for p in sys.argv[1:]) * 1000 / os.sysconf("SC_CLK_TCK")))' $m $(ps --ppid $m -o pid=); }

echo "== igualdad"
for n in Eg Et Eo; do
	case $n in Eg) o="$A -d opmelt.paginas=2m"; e="texto=2m opcache=2m";; Et) o="$A -d opmelt.paginas=texto"; e="texto=2m opcache=normal";; Eo) o="$A -d opmelt.paginas=opcache"; e="texto=4k opcache=2m";; esac
	sirve "$o"; python3 compara.py rutas.txt > $O/igualdad-rutas-$n.txt || true; grep -E "^(DISTINTA|distintas)" $O/igualdad-rutas-$n.txt | sed "s/^/$n: /"; grep -q "^distintas: 0" $O/igualdad-rutas-$n.txt
	x=$(info 8602 "$e"); echo "$n: $x" | tee -a $O/paginas.txt
done
sirve "$A -d opmelt.paginas=2m"
for c in $W D/ D/user/login; do case $c in W*) echo "8603 ${c#W}";; D*) echo "8601 ${c#D}";; esac; done > $O/rutas-medidas.txt
python3 compara.py $O/rutas-medidas.txt > $O/igualdad-medidas.txt || true; grep -E "^(DISTINTA|distintas)" $O/igualdad-medidas.txt; grep -q "^distintas: 0" $O/igualdad-medidas.txt
while read p r; do for q in $p $((p + 1)); do curl -s -o /dev/null -w "%{http_code} %{redirect_url}\n" "localhost:$q$r" | sed "s/localhost:860[1-4]/HOST/"; done | paste -d'|' - - | sed "s#^#$p $r #"; done < rutas.txt > $O/redirecciones.txt
awk -F'|' '{split($1, a, " "); if (a[3] " " a[4] != $2) {m=1; print "redireccion distinta:", $0}} END {exit m}' $O/redirecciones.txt || { echo "redirecciones con Eg: mismo codigo y destino en las 25 rutas: NO"; exit 1; }; echo "redirecciones con Eg: mismo codigo y destino en las 25 rutas"

echo "== 1. pico de memoria"
python3 memoria-paginas.py "VARIANTES=P E Eg" "CASOS=$W D/ D/user/login" PETICIONES=10 GUARDA=$O/memoria.json | tee $O/memoria.txt
grep -q "^criterio de memoria (Eg <= P en la mediana del pico de cada pagina): cumple" $O/memoria.txt && echo "pico (Eg <= P en cada pagina): cumple" > $O/criterios.txt || echo "pico (Eg <= P en cada pagina): NO cumple" > $O/criterios.txt

echo "== 2. partes"
for x in Et Eo; do
	python3 rota.py 18 8 "VARIANTES=P Eg $x" "CASOS=$W" GUARDA=$O/rota-$x-wordpress.json | grep -v "^reinicio" | tee $O/rota-$x-wordpress.txt
	python3 rota.py 18 8 "VARIANTES=P Eg $x" "CASOS=D/ D/user/login" NEUTRO=1 GUARDA=$O/rota-$x-drupal.json | grep -v "^reinicio" | tee $O/rota-$x-drupal.txt
done

echo "== 3. PSS de un solo servidor"
for orden in "P Et Eo Eg" "Et Eg P Eo" "Eo P Eg Et" "Eg Eo Et P"; do for v in $orden; do
	case $v in P) o="$OPC"; e="-";; Et) o="$A -d opmelt.paginas=texto"; e="texto=2m opcache=normal";; Eo) o="$A -d opmelt.paginas=opcache"; e="texto=4k opcache=2m";; Eg) o="$A -d opmelt.paginas=2m"; e="texto=2m opcache=2m";; esac
	solo "$o"; antes=$(ps --ppid $(cat /run/nativo.pid) -o pid= | sort | tr -d ' \n')
	for i in $(seq 10); do paginas 8602 8604; done; x=$(info 8602 "$e")
	sleep 3; [ "$(ps --ppid $(cat /run/nativo.pid) -o pid= | sort | tr -d ' \n')" = "$antes" ] || { echo "los trabajadores cambiaron durante la medida"; exit 1; }
	grupo /run/nativo.pid > $O/pss-$v-$(echo $orden | tr -d ' ').txt; echo "$v $(awk '{p+=$2; s+=$3} END {print p, s, NR}' $O/pss-$v-$(echo $orden | tr -d ' ').txt) $x"
done; done | tee $O/pss-solo.txt

echo "== 4. arranque"
for p in base jit nativo; do [ -f /run/$p.pid ] && kill $(cat /run/$p.pid) 2>/dev/null || true; done; sleep 1
DIRX="-d extension_dir=$(php-config --extension-dir)"
arranca() {   # solo el servidor nativo, arrancado aqui; imprime los ms hasta que php-fpm -D vuelve (el maestro, listo) y hasta que estan sus 4 trabajadores
	[ -f /run/nativo.pid ] && kill $(cat /run/nativo.pid) 2>/dev/null && sleep 1 || true
	t0=$(date +%s%N); env -u NATIVO_LIB python3 cpu-proceso.py /run/arranque-nativo.ms php-fpm -R -c /obra/php-web.ini -y /obra/fpm-nativo.conf $DIRX $1 -D; t1=$(date +%s%N)
	for i in $(seq 2000); do [ "$(ps --ppid $(cat /run/nativo.pid) -o pid= | wc -l)" -ge 4 ] && break; sleep 0.001; done; t2=$(date +%s%N)
	[ "$(ps --ppid $(cat /run/nativo.pid) -o pid= | wc -l)" = 4 ] || { echo "no aparecieron los 4 trabajadores" >&2; exit 1; }; echo $(( (t1 - t0) / 1000000 )) $(( (t2 - t0) / 1000000 ))   # 4 procesos creados (no que hayan acabado de iniciarse); el sondeo cuesta unos ms
}
for k in $(seq 10); do for s in W D; do for v in $([ $((k % 2)) = 1 ] && echo P Eg || echo Eg P); do
	[ $v = Eg ] && { o="$A -d opmelt.paginas=2m"; e="texto=2m opcache=2m"; } || { o="$OPC"; e="-"; }
	t=$(arranca "$o"); [ $s = D ] && DB
	r=$(curl -s -o /dev/null -w '%{http_code} %{time_total}' localhost:$([ $s = W ] && echo 8604 || echo 8602)/); [ "${r% *}" = 200 ] || { echo "primera pagina de $s: ${r% *}"; exit 1; }
	sleep 2; c=$(cpu /run/nativo.pid); x=$(info 8602 "$e"); echo "$k $s $v $t $(cat /run/arranque-nativo.ms) ${r#* } $c"
done; done; done | tee $O/arranque.txt
python3 - $O/arranque.txt <<'FIN' | tee $O/arranque-resumen.txt
import statistics as st, sys
d = {}
for l in open(sys.argv[1]):
    k, s, v, t, w, a, r, c = l.split(); d.setdefault((s, v), []).append((float(t), float(a), float(r) * 1000, float(c), float(w)))
nom = ('retorno de php-fpm -D', 'CPU al arrancar', 'primera pagina', 'CPU de maestro y trabajadores', 'los 4 trabajadores')
for (s, v), x in sorted(d.items()): print(f'{"WordPress" if s == "W" else "Drupal"} {v}: ' + ', '.join(f'{nom[j]} {st.median(y[j] for y in x):.0f} ms ({min(y[j] for y in x):.0f}-{max(y[j] for y in x):.0f})' for j in (0, 4, 1, 2, 3)))
m = lambda s, v, j: st.median(y[j] for y in d[(s, v)])
marca = [f'{"WordPress" if s == "W" else "Drupal"}: {t}' for s in 'WD' for t, j, f in (('CPU al arrancar', 1, lambda a, b: a > b + 20), ('los 4 trabajadores', 4, lambda a, b: a > b + 50), ('primera pagina', 2, lambda a, b: a > 1.1 * b)) if f(m(s, 'Eg', j), m(s, 'P', j))]
print('arranque: ' + ('Eg pasa a P en ' + '; '.join(marca) if marca else 'Eg no pasa a P en mas de 20 ms de CPU al arrancar, 50 ms en tener los 4 trabajadores ni un 10 % en la primera pagina'))
FIN

echo "== 5. tres pools en un maestro"
sed -e 's#/run/nginx-n.pid#/run/nginx-pools.pid#; s#/obra/nginx.log#/obra/nginx-pools.log#' \
    -e 's#map $server_port $sock {[^}]*}#map $server_port $sock { 8611 /run/pool-a.sock; 8613 /run/pool-a.sock; 8621 /run/pool-b.sock; 8623 /run/pool-b.sock; 8631 /run/pool-c.sock; 8633 /run/pool-c.sock; }#' \
    -e 's#listen 8601; listen 8602; listen 8605;#listen 8611; listen 8621; listen 8631;#; s#listen 8603; listen 8604; listen 8606;#listen 8613; listen 8623; listen 8633;#' /trabajo/docker/nginx.conf > /obra/nginx-pools.conf
grep -q 8633 /obra/nginx-pools.conf && ! grep -q "860[1-6]" /obra/nginx-pools.conf || { echo "nginx-pools.conf mal hecha"; exit 1; }
{ printf '[global]\npid=/run/pools.pid\nerror_log=/obra/fpm-pools.log\n'; for x in a b c; do printf '[%s]\nuser=www-data\ngroup=www-data\nlisten=/run/pool-%s.sock\nlisten.mode=0666\npm=static\npm.max_children=4\nclear_env=no\ncatch_workers_output=yes\n' $x $x; done; } > /obra/fpm-pools.conf
pools() { [ -f /run/pools.pid ] && kill $(cat /run/pools.pid) 2>/dev/null && sleep 1; env -u NATIVO_LIB php-fpm -R -c /obra/php-web.ini -y /obra/fpm-pools.conf -d extension_dir=$(php-config --extension-dir) $1 -D; sleep 2; }
nginx -c /obra/nginx-pools.conf
LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1; sirve "$A"; pools "$A -d opmelt.paginas=2m"   # igualdad: el PHP oficial (8601/8603) frente a cada pool con Eg
for d in 10 20 30; do COMPARA_DESPLAZA=$d python3 compara.py rutas.txt > $O/igualdad-pool-$d.txt || true; grep -E "^(DISTINTA|distintas)" $O/igualdad-pool-$d.txt | sed "s/^/pool +$d: /"; grep -q "^distintas: 0" $O/igualdad-pool-$d.txt; done
info 8611 "texto=2m opcache=2m" | sed 's/^/pools Eg: /'
for p in base jit nativo; do kill $(cat /run/$p.pid); done; sleep 1   # el maestro de los pools, solo
for k in 1 2 3; do for v in $([ $((k % 2)) = 1 ] && echo P Eg || echo Eg P); do
	[ $v = Eg ] && { o="$A -d opmelt.paginas=2m"; e="texto=2m opcache=2m"; } || { o="$OPC"; e="-"; }
	pools "$o"; antes=$(ps --ppid $(cat /run/pools.pid) -o pid= | sort | tr -d ' \n'); [ $(ps --ppid $(cat /run/pools.pid) -o pid= | wc -l) = 12 ] || { echo "no hay 12 trabajadores"; exit 1; }
	for i in $(seq 10); do for d in 8611 8621 8631; do paginas $d $((d + 2)); done; done; x=$(info 8611 "$e")
	sleep 3; [ "$(ps --ppid $(cat /run/pools.pid) -o pid= | sort | tr -d ' \n')" = "$antes" ] || { echo "los trabajadores cambiaron durante la medida"; exit 1; }
	grupo /run/pools.pid > $O/pss-pools-$k-$v.txt; echo "$k $v $(awk '{p+=$2; s+=$3} END {print p, s, NR}' $O/pss-pools-$k-$v.txt) $x"
done; done | tee $O/pss-pools.txt
kill $(cat /run/pools.pid); nginx -c /obra/nginx-pools.conf -s stop; sleep 1

echo "== 6. tres maestros"
for k in 1 2 3; do for v in $([ $((k % 2)) = 1 ] && echo P Eg || echo Eg P); do
	[ $v = Eg ] && { o="$A -d opmelt.paginas=2m"; e="texto=2m opcache=2m"; } || { o="$OPC"; e="-"; }
	BASE_EXTRA="$o" JIT_OPC="$o" LIB= NATIVO_OPC="$o" bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1; sleep 2
	for p in base jit nativo; do [ "$(readlink -f /proc/$(cat /run/$p.pid)/exe)" = "$(readlink -f $F)" ] || { echo "$p no usa el PHP oficial"; exit 1; }; done
	antes=$(for p in base jit nativo; do ps --ppid $(cat /run/$p.pid) -o pid=; done | sort | tr -d ' \n')
	for i in $(seq 10); do paginas 8601 8603; paginas 8605 8606; paginas 8602 8604; done; x=$(for q in 8601 8605 8602; do info $q "$e"; done | sort -u | tr '\n' ' ')
	sleep 3; [ "$(for p in base jit nativo; do ps --ppid $(cat /run/$p.pid) -o pid=; done | sort | tr -d ' \n')" = "$antes" ] || { echo "los trabajadores cambiaron durante la medida"; exit 1; }
	for p in base jit nativo; do grupo /run/$p.pid; done > $O/pss-maestros-$k-$v.txt; echo "$k $v $(awk '{p+=$2; s+=$3} END {print p, s, NR}' $O/pss-maestros-$k-$v.txt) $x"
done; done | tee $O/pss-maestros.txt
python3 - $O/pss-solo.txt $O/pss-pools.txt $O/pss-maestros.txt <<'FIN' | tee $O/pss-resumen.txt
import statistics as st, sys
def lee(f, c):
    d = {}
    for l in open(f): x = l.split(); d.setdefault(x[c], []).append((int(x[c + 1]), int(x[c + 2])))
    return d
u, po, ma = lee(sys.argv[1], 0), lee(sys.argv[2], 1), lee(sys.argv[3], 1)
t = lambda d, v: st.median(p + s for p, s in d[v])   # PSS + SwapPss, KB
sw = [f for f, d in (('un servidor', u), ('tres pools', po), ('tres maestros', ma)) if any(s for v in d for p, s in d[v])]
for v in u: print(f'un servidor, {v}: PSS + SwapPss mediana {t(u, v)} KB; {v} - P: {t(u, v) - t(u, "P")} KB')
print(f'tres pools en un maestro: Eg - P {t(po, "Eg") - t(po, "P")} KB; tres maestros: Eg - P {t(ma, "Eg") - t(ma, "P")} KB; un servidor: Eg - P {t(u, "Eg") - t(u, "P")} KB')
print('SwapPss: ' + ('distinto de 0 en ' + ', '.join(sw) if sw else '0 en todas'))
b = t(u, 'Eg') - t(u, 'P'); r = [p + s for v in ('P', 'Eg') for p, s in u[v]]   # con un coste de Eg menor de 1 MB o que no supera la dispersion de P y Eg, la mitad no se puede decidir
claro = b >= 1024 and b > (max(p + s for p, s in u['P']) - min(p + s for p, s in u['P'])) + (max(p + s for p, s in u['Eg']) - min(p + s for p, s in u['Eg']))
print('mitad del coste de Eg (regla de la opcion barata): ' + (', '.join(f'{v} {"cumple" if t(u, v) - t(u, "P") <= b / 2 else "no cumple"}' for v in ('Et', 'Eo')) if claro else f'SIN CONCLUIR (coste de Eg {b} KB, poco claro)'))
FIN
LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1 || true
grep -h "^veredicto" $O/rota-E[to]-*.txt | tee -a $O/criterios.txt
echo "fin $(date)"; echo completa > $O/ESTADO
