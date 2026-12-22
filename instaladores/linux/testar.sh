#!/usr/bin/env bash
# Abre o AppImage em uma tela virtual, com dados fictícios, e confere se continua aberto.
set -euo pipefail

export PIZZARIA_DIR
PIZZARIA_DIR=$(mktemp -d)
export APPIMAGE_EXTRACT_AND_RUN=1
# Um grupo próprio: encerrar só o xvfb-run deixaria o programa aberto.
setsid xvfb-run -a -s "-screen 0 1280x860x24" "$1" --demo &
processo=$!
for _ in $(seq 30); do
    sleep 1
    [ -f "$PIZZARIA_DIR/demonstracao/pizzaria.db" ] && break
done
sleep 8
if [ ! -f "$PIZZARIA_DIR/demonstracao/pizzaria.db" ] || ! kill -0 "$processo"; then
    kill -- "-$processo" 2>/dev/null || true
    echo "O programa não abriu." >&2
    exit 1
fi
kill -- "-$processo"
echo "O AppImage abriu."
