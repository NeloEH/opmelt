#!/bin/bash
# motor-simbolos.sh : PHP-FPM con las mismas opciones que la imagen oficial (-O2, codigo reubicable, sin perfil) pero sin quitar los simbolos.
# Deja /obra/motor/fpm-oficial-simbolos (y cli-oficial-simbolos): sirve para perfilar (pruebas/bucles.py necesita los nombres de las funciones internas del motor).
set -e
unset PHP_CFLAGS PHP_CPPFLAGS PHP_LDFLAGS
D=/obra/motor/oficial-simbolos; M=/obra/motor
if [ ! -f $D/Makefile ]; then
 mkdir -p $D; tar xf /usr/src/php.tar.xz -C $D --strip-components=1; cd $D
 F="-fstack-protector-strong -fpic -fpie -O2 -D_LARGEFILE_SOURCE -D_FILE_OFFSET_BITS=64"
 CFLAGS="$F" CPPFLAGS="$F" LDFLAGS="-Wl,-O1 -pie" PHP_UNAME="Linux - Docker" PHP_BUILD_PROVIDER="https://github.com/docker-library/php" ./configure --build=x86_64-linux-gnu --prefix=$M/inst --with-config-file-path=/usr/local/etc/php --with-config-file-scan-dir=/usr/local/etc/php/conf.d --enable-option-checking=fatal --with-mhash --with-pic --enable-mbstring --enable-mysqlnd --with-password-argon2 --with-sodium=shared --with-pdo-sqlite=/usr --with-sqlite3=/usr --with-curl --with-iconv --with-openssl --with-readline --with-zlib --disable-phpdbg --with-pear --with-libdir=lib/x86_64-linux-gnu --disable-cgi --enable-fpm --with-fpm-user=www-data --with-fpm-group=www-data > $M/oficial-simbolos-conf.log 2>&1
fi
cd $D; make -j12 sapi/fpm/php-fpm > $M/oficial-simbolos.log 2>&1 || { tail -5 $M/oficial-simbolos.log | cut -c1-300; exit 1; }
cp sapi/fpm/php-fpm $M/fpm-oficial-simbolos.n; mv -f $M/fpm-oficial-simbolos.n $M/fpm-oficial-simbolos; $M/fpm-oficial-simbolos -v | head -1
make -j12 sapi/cli/php >> $M/oficial-simbolos.log 2>&1 && cp sapi/cli/php $M/cli-oficial-simbolos   # el mismo PHP en consola, para validar el muestreador
