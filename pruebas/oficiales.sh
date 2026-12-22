#!/bin/bash
# Pruebas oficiales de PHP. oficiales.sh <graba|nativo|base|motor> <salida>; «motor» prueba el ejecutable indicado en PHP
cd /obra/php-src 2>/dev/null || { mkdir -p /obra/php-src; cp -r /usr/src/php/{run-tests.php,Zend,tests,ext} /obra/php-src/; cd /obra/php-src; }
O="-d zend_extension=/obra/ext/modules/opmelt.so -d opcache.enable_cli=1 -d opcache.jit=disable -d opcache.file_update_protection=0"
[ -n "$PHP" ] && O="$O -d extension_dir=$(php-config --extension-dir)"
case $1 in graba) export NATIVO_GRABA=/obra/of.vol; rm -f /obra/of.vol;; nativo) export NATIVO_LIB=/obra/of.so;; esac
export NO_INTERACTION=1 TEST_PHP_EXECUTABLE=${PHP:-/usr/local/bin/php} SKIP_ONLINE_TESTS=1 SKIP_SLOW_TESTS=1 TEST_PHP_JUNIT=
php run-tests.php -q -j10 --set-timeout 60 -W $2 $O ${DIRS:-Zend/tests tests/lang tests/classes tests/output tests/basic ext/standard/tests ext/spl/tests ext/pcre/tests ext/json/tests ext/date/tests ext/reflection/tests ext/opcache/tests ext/mbstring/tests ext/ctype/tests ext/random/tests ext/tokenizer/tests ext/dom/tests ext/simplexml/tests ext/filter/tests ext/hash/tests ext/session/tests} 2>&1 | tail -14
