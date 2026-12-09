#!/usr/bin/env bash
# Baixa das releases do GitHub os pacotes que vão para o repositório: os das
# versões mais recentes que já saíram com o nome "botroom" e com o .rpm assinado.
# Uso:  bash platforms/linux/repo/baixar.sh <pasta de saída> [quantas versões, padrão 3]
# Precisa do gh autenticado (GH_TOKEN) e de GH_REPO ou de estar dentro do repositório.
set -euo pipefail
mkdir -p "$1"
saida="$(cd "$1" && pwd)"
quantas="${2:-3}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

pegas=0
for tag in $(gh release list --exclude-drafts --exclude-pre-releases --limit 30 --json tagName --jq '.[].tagName'); do
    [ "$pegas" -lt "$quantas" ] || break
    rm -rf "$tmp/r"
    mkdir "$tmp/r"
    gh release download "$tag" --dir "$tmp/r" --pattern 'BotRoom-linux-amd64.deb' --pattern 'BotRoom-linux-x86_64.rpm' 2>/dev/null || true
    deb="$tmp/r/BotRoom-linux-amd64.deb"
    rpm="$tmp/r/BotRoom-linux-x86_64.rpm"
    if [ ! -f "$deb" ] || [ ! -f "$rpm" ]; then echo "$tag: sem pacotes de Linux, fica de fora"; continue; fi
    if [ "$(dpkg-deb -f "$deb" Package)" != "botroom" ]; then echo "$tag: pacote com o nome antigo, fica de fora"; continue; fi
    if rpm -qp --qf '%{RSAHEADER:pgpsig}%{SIGPGP:pgpsig}' "$rpm" 2>/dev/null | grep -qx '\((none)\)*'; then
        echo "$tag: .rpm sem assinatura, fica de fora"
        continue
    fi
    mv "$deb" "$saida/$tag-BotRoom-linux-amd64.deb"
    mv "$rpm" "$saida/$tag-BotRoom-linux-x86_64.rpm"
    echo "$tag: entra"
    pegas=$((pegas + 1))
done
[ "$pegas" -gt 0 ] || { echo "nenhuma release com pacotes prontos para o repositório"; exit 1; }
