#!/usr/bin/env bash
# Monta dois repositórios de teste, assinados com uma chave descartável criada
# na hora: um só com a versão atual e outro com a atual e a seguinte. Servem
# para ensaiar instalar e atualizar pelo apt e pelo dnf (repositorio.sh).
# Uso:  bash platforms/linux/tests/montar-teste.sh <pacotes atuais> <pacotes seguintes> <saída> <endereço>
# Roda no Linux, com gpg, apt-utils, rpm e createrepo-c instalados.
set -euo pipefail
atuais="$(cd "$1" && pwd)"
seguintes="$(cd "$2" && pwd)"
mkdir -p "$3"
saida="$(cd "$3" && pwd)"
repo="$(cd "$(dirname "$0")/../repo" && pwd)"

export GNUPGHOME="$(mktemp -d)"
chmod 700 "$GNUPGHOME"
trabalho="$(mktemp -d)"
trap 'rm -rf "$GNUPGHOME" "$trabalho"' EXIT
gpg --batch --quiet --passphrase 'senha-de-teste' --pinentry-mode loopback \
    --quick-generate-key 'BotRoom (chave de teste) <teste@example.invalid>' rsa4096 sign 1d
export BOTROOM_GPG_KEY="teste@example.invalid"
export BOTROOM_GPG_PASSPHRASE='senha-de-teste'
export BOTROOM_REPO_URL="$4"

mkdir -p "$trabalho/v1" "$trabalho/v2"
cp "$atuais"/*.deb "$atuais"/*.rpm "$trabalho/v1/"
cp "$trabalho/v1"/* "$trabalho/v2/"
for f in "$seguintes"/*.deb "$seguintes"/*.rpm; do cp "$f" "$trabalho/v2/seguinte-$(basename "$f")"; done
for rpm in "$trabalho"/v1/*.rpm "$trabalho"/v2/*.rpm; do bash "$repo/assinar-rpm.sh" "$rpm"; done

bash "$repo/montar.sh" "$trabalho/v1" "$saida/v1"
bash "$repo/montar.sh" "$trabalho/v2" "$saida/v2"
