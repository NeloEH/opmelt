# mide.sh <vueltas> <nombre de biblioteca>... : compara cada biblioteca con PHP
N=$1; shift
for r in "$@"; do echo "== $r"; LIB=/obra/$r.so FIJO=2 HIJOS=1 bash /trabajo/docker/sirve.sh nativo 2>/dev/null; sleep 1; for p in 1 2 3 4 5 6; do for k in 1 2 3; do curl -s -o /dev/null localhost:860$p/; done; done;  python3 /trabajo/pruebas/bench.py $N corto; done
