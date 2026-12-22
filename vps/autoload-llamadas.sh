#!/bin/bash
# autoload-llamadas.sh, dentro del contenedor en el VPS (0.2.6): las dos mediciones que en el portatil salieron con ±1 %.
#   1. Autoloader de Composer optimizado frente al de siempre en Drupal (Po/Ps; criterio: extremo superior < 0,99; control P/Po, el mismo autoloader).
#   2. Cache de llamadas por nombre en WordPress (K/P; criterio: extremo superior < 0,99; control K/E).
# Antes de medir, salida igual que PHP en las 25 rutas con cada variante (si no, se para). Resultados en /trabajo/vps/resultados-0.2.6-<fecha>/.
set -e -o pipefail
cd /trabajo/pruebas; O=/trabajo/vps/resultados-0.2.6-$(date +%Y%m%d-%H%M%S); mkdir -p $O; exec > >(tee $O/mide.log) 2>&1
echo "inicio $(date)"; nproc
cp /trabajo/ext/* /obra/ext/ && cd /obra/ext && { grep -qs opmelt.la Makefile || { phpize && ./configure; } > /dev/null; } && make > /dev/null && sha256sum modules/opmelt.so | tee $O/binarios.txt; cd /trabajo/pruebas
bash autoload-variantes.sh pon | tee $O/autoload.txt
igual() { LIB= ENV_NATIVO="$1" bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1; sleep 2; python3 compara.py rutas.txt > $O/igualdad-$2.txt; grep -E "^(DISTINTA|distintas)" $O/igualdad-$2.txt; grep -q "^distintas: 0" $O/igualdad-$2.txt; }
igual OPMELT_CLASSMAP=sin sin; igual OPMELT_CLASSMAP=opt opt; igual NATIVO_LLAMADAS=1 llamadas
python3 rota.py 18 8 "VARIANTES=Ps Po P" "CASOS=D/ D/node/1 D/user/login D/taxonomy/term/1" GUARDA=$O/rota-autoload.json | grep -v "^reinicio" | tee $O/rota-autoload.txt
python3 rota.py 18 8 "VARIANTES=P E K" "CASOS=W/ W/?s=camino W/?paged=3 W/feed/" GUARDA=$O/rota-llamadas.json | grep -v "^reinicio" | tee $O/rota-llamadas.txt
bash autoload-variantes.sh quita; LIB= bash /trabajo/docker/sirve.sh nativo >/dev/null 2>&1
echo "fin $(date)"; echo completa > $O/ESTADO
