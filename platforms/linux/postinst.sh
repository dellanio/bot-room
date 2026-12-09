#!/bin/sh
# Depois de instalar ou atualizar o pacote: liga o serviço do hub e o (re)inicia.
# Serve ao .deb e ao .rpm. Sem systemd (contêiner, chroot) não faz nada.
set -e
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    systemctl daemon-reload || true
    systemctl enable botroom.service >/dev/null 2>&1 || true
    systemctl restart botroom.service || true
fi
exit 0
