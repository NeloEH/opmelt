#!/bin/bash
# empaqueta.sh [salida.tar.gz] : en el equipo de desarrollo, empaqueta el proyecto tal como esta (con los cambios sin commit) para llevarlo a un VPS.
# Lleva los archivos que Git sigue y los nuevos que no ignora (sin .env, sin volumenes, sin documentacion/capturas), y un MANIFIESTO con la
# revision de Git, si hay cambios sin commit y la suma SHA-256 de cada archivo, para saber despues exactamente que se midio.
set -e
cd "$(dirname "$0")/.."
S=${1:-opmelt-vps-$(date +%Y%m%d-%H%M).tar.gz}
L=$(mktemp)
git ls-files --cached --others --exclude-standard | grep -v -E '^(\.env|documentacion/capturas/|\.ai-collaboration/|C:/)' | grep -v '__pycache__' | while read -r f; do [ -f "$f" ] && echo "$f"; done | sort > "$L"
{ echo "revision $(git rev-parse HEAD)"; echo "cambios_sin_commit $(git status --porcelain | wc -l)"; echo "fecha $(date -u +%Y-%m-%dT%H:%M:%SZ)"; echo; xargs -d '\n' sha256sum < "$L"; } > vps/MANIFIESTO
echo vps/MANIFIESTO >> "$L"
tar --force-local -czf "$S" -T "$L"; rm -f "$L"
echo "$S: $(wc -c < "$S") bytes, $(( $(wc -l < vps/MANIFIESTO) - 4 )) archivos"
