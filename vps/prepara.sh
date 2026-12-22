#!/bin/bash
# prepara.sh : en el VPS (Linux x86-64 con Docker), dentro de la carpeta descomprimida. Comprueba la maquina, construye la imagen e instala
# Drupal 11.5.0 y WordPress 7.2 (las versiones medidas) con su contenido, graba lo que usan las paginas y deja los servidores abiertos.
# No toca nada fuera de los contenedores y volumenes de este proyecto. Despues: docker compose exec taller bash /trabajo/vps/mide.sh
set -e
cd "$(dirname "$0")/.."
if [ -f vps/MANIFIESTO ]; then echo "== archivos"; tail -n +5 vps/MANIFIESTO | sha256sum -c --quiet || { echo "algun archivo no coincide con vps/MANIFIESTO"; exit 1; }; echo "todos coinciden con vps/MANIFIESTO ($(sed -n 1p vps/MANIFIESTO))"
else echo "aviso: sin vps/MANIFIESTO (no viene de empaqueta.sh): no se puede comprobar que se mide lo empaquetado"; fi
echo "== maquina"; uname -m; uname -r; nproc; grep -m1 "model name" /proc/cpuinfo || true; free -g | head -2
[ "$(uname -m)" = x86_64 ] || { echo "hace falta x86-64"; exit 1; }
command -v docker >/dev/null || { echo "hace falta Docker (con el plugin compose)"; exit 1; }
echo "perf_event_paranoid: $(cat /proc/sys/kernel/perf_event_paranoid)   (los contadores desde el contenedor necesitan 1 o menos; lo cambia el administrador del VPS)"
echo "THP: $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
grep -qw -E "hypervisor" /proc/cpuinfo && echo "maquina virtual: los contadores de hardware dependen de que el proveedor los exponga (mide.sh lo comprueba)"
echo "== imagen e instalacion"
docker compose up -d --build
docker compose exec -e DRUPAL_V=11.5.0 -e WP_V=7.2 taller bash /trabajo/docker/todo.sh
echo "== listo. Siguiente: docker compose exec taller bash /trabajo/vps/mide.sh"
