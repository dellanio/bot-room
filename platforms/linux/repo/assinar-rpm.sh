#!/usr/bin/env bash
# Assina um pacote .rpm com a chave do projeto, antes de ele ir para a release.
# Uso:  BOTROOM_GPG_KEY=... bash platforms/linux/repo/assinar-rpm.sh <arquivo.rpm>
set -euo pipefail
source "$(dirname "$0")/gpg.sh"
assina_rpm "$1"
rpm_assinado "$1" || { echo "o pacote $1 continuou sem assinatura"; exit 1; }
echo "assinado: $1"
