FROM php:8.5.13-fpm-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends git unzip libpng-dev libjpeg-dev libwebp-dev libfreetype-dev libicu-dev libzip-dev mariadb-client procps gdb time nginx linux-perf curl python3 \
 && docker-php-ext-configure gd --with-jpeg --with-webp --with-freetype && docker-php-ext-install -j12 gd pdo_mysql mysqli intl zip \
 && docker-php-source extract
COPY --from=composer:2 /usr/bin/composer /usr/bin/composer
COPY --from=rust:1-bookworm /usr/local/cargo /usr/local/cargo
COPY --from=rust:1-bookworm /usr/local/rustup /usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
WORKDIR /trabajo
