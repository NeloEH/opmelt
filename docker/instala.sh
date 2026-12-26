#!/bin/bash
# instala.sh : Drupal y WordPress de prueba con contenido, y la extension compilada. Solo hace lo que falte.
# DRUPAL_V y WP_V fijan las versiones (por ejemplo 11.5.0 y 7.2, las medidas): con otras, las huellas de las funciones no coinciden con uso-68.txt.
set -e
install -m755 /trabajo/docker/php-cli.sh /usr/local/bin/n
export COMPOSER_ALLOW_SUPERUSER=1 COMPOSER_MEMORY_LIMIT=-1
until mariadb-admin --skip-ssl -hdb -uroot -plocal ping >/dev/null 2>&1; do sleep 2; done
mariadb --skip-ssl -hdb -uroot -plocal -e "create database if not exists wp; create database if not exists drupal"
cd /sitio
[ -d drupal/vendor ] || composer create-project -n --no-progress drupal/recommended-project:${DRUPAL_V:-^11} drupal 2>&1 | tail -3
cd drupal; [ -x vendor/bin/drush ] || composer require -n --no-progress "drush/drush:${DRUSH_V:-^13.8}" 2>&1 | tail -2
# Autoloader de Composer optimizado (mapa de clases completo): un 5 % menos de CPU en Drupal con PHP oficial (0.2.6). AUTOLOAD=sin deja el de siempre.
[ "${AUTOLOAD:-}" = sin ] || { composer config optimize-autoloader true && composer dump-autoload -n --optimize 2>&1 | tail -1; }
[ -f web/sites/default/settings.php ] || php -d memory_limit=1G vendor/drush/drush/drush.php si standard -y --db-url=mysql://root:local@db/drupal --site-name="Drupal de prueba" --account-name=admin --account-pass=admin 2>&1 | tail -3
cd /sitio; curl -sfL -o /usr/local/bin/wp https://raw.githubusercontent.com/wp-cli/builds/gh-pages/phar/wp-cli.phar; chmod +x /usr/local/bin/wp
mkdir -p wp; cd wp; W="php -d memory_limit=1G /usr/local/bin/wp --allow-root"
[ -f wp-load.php ] || $W core download ${WP_V:+--version=$WP_V} 2>&1 | tail -1
[ -f wp-config.php ] || $W config create --dbname=wp --dbuser=root --dbpass=local --dbhost=db --skip-check
$W core is-installed 2>/dev/null || $W core install --url=http://localhost:8603 --title="WordPress de prueba" --admin_user=admin --admin_password=admin --admin_email=admin@example.test --skip-email
echo INSTALADO; $W core version; cd ../drupal; php vendor/drush/drush/drush.php st --field=drupal-version
if [ ! -f /sitio/.contenido ]; then
 DR="php -d memory_limit=1G vendor/drush/drush/drush.php"
 for r in standard article_comment article_tags page_content_type content_search; do $DR recipe ../web/core/recipes/$r 2>&1 | grep -E "OK|rror" || true; done
 $DR en -y contact media media_library responsive_image
 $DR php:eval 'if (!\Drupal\views\Entity\View::load("frontpage")) { $c = \Symfony\Component\Yaml\Yaml::parseFile(DRUPAL_ROOT . "/core/tests/fixtures/config_install/multilingual/views.view.frontpage.yml"); unset($c["uuid"], $c["_core"]); $c["status"] = true; \Drupal\views\Entity\View::create($c)->save(); }'
 $DR scr /trabajo/pruebas/contenido.php; $DR sqlq "update node_field_data set changed=changed-nid; update node_field_revision set changed=changed-nid"; $DR cr
 cd /sitio/wp; $W rewrite structure '/%postname%/'; $W eval-file /trabajo/pruebas/contenido-wp.php
 # el mismo WordPress responde en 8603 y en 8604, sin tareas ni peticiones de fondo
 sed -i "/^require_once.*wp-settings/i if (isset(\$_SERVER['HTTP_HOST'])) { define('WP_HOME', 'http://' . \$_SERVER['HTTP_HOST']); define('WP_SITEURL', WP_HOME); } define('DISABLE_WP_CRON', true); define('WP_HTTP_BLOCK_EXTERNAL', true); define('AUTOMATIC_UPDATER_DISABLED', true);" wp-config.php
 touch /sitio/.contenido
fi
cp /trabajo/pruebas/web/_*.php /sitio/drupal/web/; cp /trabajo/pruebas/web/_todo.php /sitio/wp/
chown -R www-data /sitio/drupal/web/sites/default /sitio/wp/wp-content
mkdir -p /obra/ext; cp /trabajo/ext/* /obra/ext/; cd /obra/ext; grep -qs opmelt.la Makefile || { phpize && ./configure; } >/dev/null; make 2>&1 | grep -E "error:|warning:" || true
ls -la /obra/ext/modules/opmelt.so
