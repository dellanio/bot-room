#!/bin/sh
# Depois de remover o pacote: o systemd esquece a unidade. Os dados da sala
# (/var/lib/botroom) ficam onde estão.
set -e
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    systemctl daemon-reload || true
fi
exit 0
