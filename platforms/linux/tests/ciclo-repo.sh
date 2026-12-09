#!/usr/bin/env bash
# Roda DENTRO de um contêiner com systemd, como root, uma fase por chamada, com
# os mesmos comandos que o usuário roda (só sem o sudo, que aqui não existe).
# Uso:  bash ciclo-repo.sh <instalar|atualizar|remover> <endereço> [versão esperada]
set -euo pipefail
fase="$1"
url="$2"
esperada="${3:-}"
sudo() { "$@"; }
apt_() { command -v apt-get >/dev/null 2>&1; }
if apt_; then export DEBIAN_FRONTEND=noninteractive; fi
# os espelhos das distros às vezes devolvem 404 no meio de uma sincronização
insiste() {
    for n in 1 2 3 4; do
        if "$@"; then return 0; fi
        echo "tentativa $n falhou: $*"
        sleep 30
        if apt_; then apt-get update -qq || true; fi
    done
    return 1
}
versao() { if apt_; then dpkg-query -W -f='${Version}' botroom; else rpm -q --qf '%{VERSION}' botroom; fi; }
espera_hub() {
    for _ in $(seq 1 60); do
        if curl -fsS http://127.0.0.1:8780/healthz >/dev/null 2>&1; then return 0; fi
        sleep 1
    done
    echo "FALHA: o hub não respondeu"; journalctl -u botroom.service --no-pager -n 40 || true; return 1
}
confere() {
    espera_hub
    echo "botroom $(versao): serviço $(systemctl is-active botroom.service), $(systemctl is-enabled botroom.service)"
    [ "$(versao)" = "$esperada" ] || { echo "FALHA: esperava a versão $esperada"; exit 1; }
    systemctl is-enabled --quiet botroom.service
}

case "$fase" in
instalar)
    echo "==> Adicionar o repositório e instalar"
    if apt_; then
        (set -x
        curl -fsSL "$url/botroom.gpg" | sudo tee /usr/share/keyrings/botroom.gpg >/dev/null
        echo "deb [arch=amd64 signed-by=/usr/share/keyrings/botroom.gpg] $url/apt stable main" | sudo tee /etc/apt/sources.list.d/botroom.list
        sudo apt-get update -qq
        insiste sudo apt-get install -y -qq botroom >/dev/null)
        apt-cache policy botroom | sed -n 1,6p
    else
        (set -x
        curl -fsSL "$url/rpm/botroom.repo" | sudo tee /etc/yum.repos.d/botroom.repo
        insiste sudo dnf install -y -q botroom >/dev/null)
        rpm -q --qf 'assinatura do pacote: %{RSAHEADER:pgpsig}\n' botroom
    fi
    confere
    ;;
atualizar)
    # Só o botroom: atualizar o sistema inteiro troca o systemd do contêiner no meio do teste.
    echo "==> Atualizar pelo gerenciador de pacotes"
    if apt_; then
        (set -x; sudo apt-get update -qq; insiste sudo apt-get install -y -qq --only-upgrade botroom >/dev/null)
    else
        (set -x; insiste sudo dnf upgrade -y -q --refresh botroom >/dev/null)
    fi
    confere
    ;;
remover)
    echo "==> Remover"
    if apt_; then (set -x; sudo apt-get remove -y -qq botroom >/dev/null); else (set -x; sudo dnf remove -y -q botroom >/dev/null); fi
    if systemctl is-active --quiet botroom.service; then echo "FALHA: o serviço continuou rodando"; exit 1; fi
    echo "pacote removido, serviço parado: ok"
    ;;
esac
