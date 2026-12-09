#!/usr/bin/env bash
# Roda DENTRO de uma máquina ou contêiner com systemd, como root: instala o
# pacote antigo "bot-room" 0.3.1, troca pelo pacote novo, confere o serviço e
# remove. Serve a Debian/Ubuntu (apt) e a Fedora (dnf).
# Uso:  bash ciclo.sh <pacote novo> <pacote antigo bot-room>
set -euo pipefail
novo="$1"
antigo="$2"

if command -v apt-get >/dev/null 2>&1; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    # os espelhos às vezes devolvem 404 no meio de uma sincronização: tenta de novo
    instala() {
        for n in 1 2 3 4; do
            if apt-get install -y -qq "$1" >/dev/null; then return 0; fi
            echo "tentativa $n falhou"; sleep 30; apt-get update -qq || true
        done
        return 1
    }
    remove() { apt-get remove -y -qq "$1" >/dev/null; }
    tem() { dpkg-query -W -f='${Status}' "$1" 2>/dev/null | grep -q "ok installed"; }
    versao() { dpkg-query -W -f='${Version}' "$1"; }
else
    instala() { dnf install -y -q "$1" >/dev/null; }
    remove() { dnf remove -y -q "$1" >/dev/null; }
    tem() { rpm -q "$1" >/dev/null 2>&1; }
    versao() { rpm -q --qf '%{VERSION}' "$1"; }
fi
command -v curl >/dev/null 2>&1 || instala curl

espera_hub() {
    for _ in $(seq 1 "${1:-40}"); do
        if curl -fsS http://127.0.0.1:8780/healthz >/dev/null 2>&1; then return 0; fi
        sleep 1
    done
    echo "FALHA: o hub não respondeu em /healthz"
    systemctl status botroom.service --no-pager || true
    journalctl -u botroom.service --no-pager -n 40 || true
    return 1
}
passo() { echo; echo "==> $*"; }

passo "Instalar o pacote antigo (bot-room 0.3.1)"
instala "$antigo"
espera_hub
echo "bot-room $(versao bot-room): serviço $(systemctl is-active botroom.service)"

passo "Trocar pelo pacote novo (botroom)"
instala "$novo"
if tem bot-room; then echo "FALHA: o pacote antigo bot-room continuou instalado"; exit 1; fi
tem botroom
# num sistema rpm o serviço é religado meio minuto depois da troca (ver postinst.sh)
espera_hub 90
echo "botroom $(versao botroom): serviço $(systemctl is-active botroom.service), $(systemctl is-enabled botroom.service)"
systemctl is-active --quiet botroom.service
systemctl is-enabled --quiet botroom.service
curl -fsS http://127.0.0.1:8780/api/v1/setup | grep -q '"needs_setup":true'
echo "sala nova, pronta para configurar: ok"

passo "Remover o pacote"
remove botroom
if tem botroom; then echo "FALHA: o pacote botroom continuou instalado"; exit 1; fi
if systemctl is-active --quiet botroom.service; then echo "FALHA: o serviço continuou rodando depois da remoção"; exit 1; fi
echo "pacote removido, serviço parado: ok"

passo "Instalar o pacote novo num sistema sem o antigo"
instala "$novo"
espera_hub
echo "botroom $(versao botroom): serviço $(systemctl is-active botroom.service), $(systemctl is-enabled botroom.service)"
remove botroom
echo
echo "CICLO COMPLETO: ok"
