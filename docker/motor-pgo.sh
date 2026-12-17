#!/bin/bash
# motor-pgo.sh : PHP 8.5.13 (mismo codigo y opciones que la imagen oficial) compilado en /obra/motor para medir que hace caliente el sitio.
set -e
apt-get install -y -qq libargon2-dev libcurl4-openssl-dev libonig-dev libreadline-dev libsodium-dev libsqlite3-dev libssl-dev libxml2-dev zlib1g-dev bison re2c >/dev/null 2>&1
mkdir -p /obra/motor && cd /obra/motor && [ -d src ] || { mkdir src && tar xf /usr/src/php.tar.xz -C src --strip-components=1; }
cd src; [ -f Makefile ] || CFLAGS="-fstack-protector-strong -fpic -fpie -O2 -D_LARGEFILE_SOURCE -D_FILE_OFFSET_BITS=64" LDFLAGS="-Wl,-O1 -pie" PHP_UNAME="Linux - Docker" PHP_BUILD_PROVIDER="https://github.com/docker-library/php" ./configure --build=x86_64-linux-gnu --prefix=/obra/motor/inst --with-config-file-path=/usr/local/etc/php --with-config-file-scan-dir=/usr/local/etc/php/conf.d --enable-option-checking=fatal --with-mhash --with-pic --enable-mbstring --enable-mysqlnd --with-password-argon2 --with-sodium=shared --with-pdo-sqlite=/usr --with-sqlite3=/usr --with-curl --with-iconv --with-openssl --with-readline --with-zlib --disable-phpdbg --with-pear --with-libdir=lib/x86_64-linux-gnu --disable-cgi --enable-fpm --with-fpm-user=www-data --with-fpm-group=www-data > /obra/motor/configure.log 2>&1
make -j12 sapi/fpm/php-fpm > /obra/motor/make0.log 2>&1; cp sapi/fpm/php-fpm /obra/motor/fpm-igual   # control: mismo compilador, sin perfil
make prof-clean >/dev/null 2>&1 || true
make -j12 prof-gen PROF_FLAGS=-fprofile-generate > /obra/motor/make1.log 2>&1; cp sapi/fpm/php-fpm /obra/motor/fpm-mide
ls -la /obra/motor/fpm-*
