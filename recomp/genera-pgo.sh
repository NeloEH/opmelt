#!/bin/bash
# genera-pgo.sh <volcado> <salida.so> <uso.txt> <repite> : dos pasadas; entre ellas se recorre el sitio para que gcc sepa que es caliente.
set -e
V=$1; S=$2; U=$3; R=$4; D=/obra/p-$(basename "$S" .so); P=$D/perfil
mkdir -p /obra/recomp && cp -r /trabajo/recomp/* /obra/recomp/ && cd /obra/recomp && cargo build --release -q 2>/dev/null
./target/release/recomp "$V" /usr/local/include/php/Zend/zend_vm_opcodes.h "$D" --usa "$U" --repite "$R" ${SEGUIDAS:+--seguidas $SEGUIDAS} --trozo ${TROZO:-2000}
cp rt.h rt.c /obra/ext/nativo.h "$D"; cd "$D"; mkdir -p "$P"; chmod 777 "$P"
I=$(php-config --includes); export CF="-O2 -fPIC -DUNIDAD -Werror=implicit-function-declaration -fno-stack-protector -fno-plt -fno-gcse -fvisibility=hidden -fno-semantic-interposition -fno-align-jumps -fno-align-loops -fno-align-labels -g0 $I -I. ${NATIVO_CFLAGS--O3 --param inline-unit-growth=400 --param max-inline-insns-auto=100 --param early-inlining-insns=60 --param large-function-growth=1000}"   # incrustar las rutinas de apoyo: menos instrucciones, pero mas codigo; solo conviene con pocas funciones
gcc -O2 -fPIC $I -I. -c tabla.c -o tabla.o
echo "void __gcov_dump(void); void nativo_vuelca_perfil(void) { __gcov_dump(); }" > vuelca.c; gcc -fPIC -c vuelca.c -o vuelca.o
pasada() { ls t[0-9]*.c | sed 's/\.c$//' | xargs -P12 -I{} gcc $CF $1 -c {}.c -o {}.o; gcc -shared -o "$S.nuevo" t[0-9]*.o tabla.o $2 && mv "$S.nuevo" "$S"; }
time pasada "-fprofile-generate -fprofile-update=prefer-atomic -fprofile-dir=$P" "vuelca.o -lgcov"
LIB=$S HIJOS=1 bash /trabajo/docker/sirve.sh nativo 2>/dev/null; sleep 1; rm -f "$P"/*   # los deja vacios el proceso que arranca, con otro dueno
for k in 1 2 3; do mariadb --skip-ssl -hdb -uroot -plocal drupal -e 'truncate cache_page;truncate cache_dynamic_page_cache;truncate cache_render;'; while read p r; do curl -s -o /dev/null "localhost:$((p+1))$r"; done < /trabajo/pruebas/rutas.txt; done; curl -s localhost:8602/_vuelca.php; echo
h=$(cat /run/nativo.pid); kill -QUIT $h; for k in $(seq 50); do grep -qs "^State:.*[SRD] " /proc/$h/status || break; sleep 0.2; done; sleep 1; ls "$P" | head -3
[ -n "$SOLO1" ] && exit; time pasada "-fprofile-use=$P -fprofile-correction -fprofile-partial-training -Wmissing-profile"
ls -la "$S"
