#!/bin/bash
# autoload-variantes.sh [pon|quita], dentro del contenedor. Deja en el Drupal de prueba los dos autoloaders de Composer: el optimizado
# (vendor/composer-opt, mapa de clases completo) y el de siempre (vendor/composer-sin). vendor/autoload.php elige uno con OPMELT_CLASSMAP=opt|sin
# (variantes Po y Ps de pruebas/variantes.py); sin la variable, el que tenga el sitio. Se generan en una copia del sitio: el sitio solo cambia
# en vendor/autoload.php (copia en /obra/autoload-copia) y en las dos carpetas nuevas. «quita» lo deshace.
set -e
D=/sitio/drupal; V=$D/vendor; C=/obra/autoload-copia; T=/tmp/drupal-autoload
if [ "$1" = quita ]; then
	[ -f $C/autoload.php ] && cp -a $C/autoload.php $V/autoload.php
	rm -rf $V/composer-opt $V/composer-sin $V/autoload-opt.php $V/autoload-sin.php $C $T; echo "autoload-variantes: quitado"; exit 0
fi
[ "$1" = pon ] || { echo "uso: autoload-variantes.sh pon|quita" >&2; exit 2; }
export COMPOSER_ALLOW_SUPERUSER=1 COMPOSER_NO_INTERACTION=1
mkdir -p $C; [ -f $C/autoload.php ] || cp -a $V/autoload.php $C/autoload.php
rm -rf $T; cp -a $D $T; cp -a $C/autoload.php $T/vendor/autoload.php; cd $T
for m in sin opt; do
	if [ $m = sin ]; then composer config optimize-autoloader false; composer dump-autoload 2>&1 | tail -1; else composer dump-autoload --optimize 2>&1 | tail -1; fi
	rm -rf $V/composer-$m; cp -a vendor/composer $V/composer-$m
	sed "s#/composer/autoload_real.php#/composer-$m/autoload_real.php#" vendor/autoload.php > $V/autoload-$m.php
	grep -q "/composer-$m/autoload_real.php" $V/autoload-$m.php
done
# el aviso va antes de todo lo demas; sin variable, el archivo hace lo mismo que el original
python3 - "$C/autoload.php" "$V/autoload.php" <<'P'
import sys
s = open(sys.argv[1]).read(); assert s.startswith('<?php\n')
l = "if (in_array(getenv('OPMELT_CLASSMAP'), ['opt', 'sin'], true)) { return require __DIR__ . '/autoload-' . getenv('OPMELT_CLASSMAP') . '.php'; }   // Opmelt: variantes del autoloader (pruebas/autoload-variantes.sh)\n"
open(sys.argv[2], 'w').write('<?php\n' + l + s[6:])
P
chown -R --reference=$C/autoload.php $V/composer-opt $V/composer-sin $V/autoload-opt.php $V/autoload-sin.php $V/autoload.php
rm -rf $T
for m in sin opt; do echo "$m: $(OPMELT_CLASSMAP=$m php $D/web/_clases.php)"; done; echo "del sitio: $(php $D/web/_clases.php)"
