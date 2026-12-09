#!/bin/sh
# Antes de remover o pacote: para e desliga o serviço. Numa atualização não faz
# nada, porque o postinst reinicia o hub com a versão nova.
# O .deb passa "remove" ou "upgrade"; o .rpm passa 0 (remoção) ou 1 (atualização).
set -e
case "$1" in
    remove | purge | 0)
        if command -v systemctl >/dev/null 2>&1 && [ -d /run/systemd/system ]; then
            systemctl disable --now botroom.service >/dev/null 2>&1 || true
        fi
        ;;
esac
exit 0
