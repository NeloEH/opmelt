#!/bin/bash
# perfil.sh <programa> <caso> <lib|-> <vueltas>: callgrind; funciones con mas instrucciones
cd /trabajo/pruebas/general; [ "$3" = - ] || export NATIVO_LIB=$3; export USE_ZEND_ALLOC=1
valgrind --tool=callgrind --callgrind-out-file=/tmp/cg.out --dump-instr=no php -d zend_extension=/obra/ext/modules/opmelt.so -d opcache.enable_cli=1 -d opcache.jit=disable -d opcache.file_update_protection=0 -d memory_limit=1G $1 $2 $4 > /dev/null 2> /tmp/cg.err
callgrind_annotate --auto=no /tmp/cg.out | grep -vE "^-|^$" | sed 's#/usr/src/php/##; s# \[.*##' | tail -n +15 | head -${5:-12}
