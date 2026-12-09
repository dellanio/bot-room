#!/bin/sh
# Depois de instalar ou atualizar o pacote: liga o serviço do hub e o (re)inicia.
# Serve ao .deb e ao .rpm. Sem systemd (contêiner, chroot) não faz nada.
set -e
if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
    systemctl daemon-reload || true
    systemctl enable botroom.service >/dev/null 2>&1 || true
    systemctl restart botroom.service || true
    # Num sistema rpm, quem troca o pacote antigo "bot-room" por este tem o serviço
    # desligado logo em seguida: o script de remoção do antigo roda depois deste.
    # Religa meio minuto mais tarde, com a troca já terminada.
    if command -v rpm >/dev/null 2>&1 && rpm -q bot-room >/dev/null 2>&1; then
        systemd-run --quiet --on-active=30 --unit=botroom-troca-de-pacote             systemctl enable --now botroom.service >/dev/null 2>&1 || true
    fi
fi
exit 0
