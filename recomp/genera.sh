#!/bin/bash
# genera.sh <volcado> <salida.so> [opciones del recompilador]. Reutiliza lo ya compilado (cache por contenido).
set -e
V=$1; S=$2; shift 2; D=/obra/c-$(basename "$S" .so)
cd /obra/recomp 2> /dev/null || true; [ -n "$YA_COMPILADO" ] || { mkdir -p /obra/recomp /obra/cache && cp -r /trabajo/recomp/* /obra/recomp/ && cd /obra/recomp && { cargo build --release -q 2>&1 | grep -A9 "^error" && exit 1 || true; }; }   # YA_COMPILADO=1: varias a la vez con el recompilador ya hecho
./target/release/recomp "$V" /usr/local/include/php/Zend/zend_vm_opcodes.h "$D" "$@"
cp rt.h rt.c /obra/ext/nativo.h "$D"; cd "$D"
I=$(php-config --includes)
export I CF="-O2 -fPIC -w -Werror=implicit-function-declaration -fno-stack-protector -fno-plt -fno-gcse -falign-functions=16 -fno-align-jumps -fno-align-loops -fno-align-labels -fvisibility=hidden -fno-semantic-interposition -g0 ${NATIVO_CFLAGS}$(for x in "$@"; do [ "$x" = --cuenta ] && echo " -DCONTAR"; done)"
export SAL=$(cat rt.h <(echo "$CF") <(php -r 'echo PHP_VERSION;') | md5sum | cut -c1-12)
cat > /tmp/cc1.sh.$$ <<'X'
h=$(md5sum < $1 | cut -c1-32); o=/obra/cache/$SAL-$h.o
[ -f $o ] || { gcc $CF $I -I. -c $1 -o $o.$$ && mv $o.$$ $o || { echo "FALLA $1"; exit 255; }; }
ln -sf $o $1.o
X
mv /tmp/cc1.sh.$$ /tmp/cc1.sh
time ls t[0-9]*.c rt.c | xargs -P12 -n1 sh /tmp/cc1.sh
gcc -O2 -fPIC $I -I. -c tabla.c -o tabla.o
gcc -shared -nodefaultlibs -o "$S.nuevo" t[0-9]*.o rt.c.o tabla.o && mv "$S.nuevo" "$S"; ls -la "$S"
