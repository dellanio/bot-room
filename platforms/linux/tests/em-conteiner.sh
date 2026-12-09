#!/usr/bin/env bash
# Sobe um contêiner com systemd da distro pedida e roda o ciclo.sh dentro dele.
# Uso:  bash platforms/linux/tests/em-conteiner.sh <imagem> [pasta dos pacotes novos]
# Exemplo:  bash platforms/linux/tests/em-conteiner.sh fedora:45
# Baixa o pacote antigo (bot-room 0.3.1) da release do GitHub.
set -euo pipefail
imagem="$1"
novos="$(cd "${2:-dist/linux}" && pwd)"
aqui="$(cd "$(dirname "$0")" && pwd)"
base="https://github.com/dellanio/bot-room/releases/download/v0.3.1"
nome="botroom-teste-$$"
# No Git Bash do Windows o docker precisa dos caminhos no formato do Windows e
# sem a conversão automática do MSYS; no Linux nada disto muda coisa alguma.
export MSYS_NO_PATHCONV=1
caminho() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else echo "$1"; fi; }

case "$imagem" in
    debian* | ubuntu*) arquivo="BotRoom-linux-amd64.deb"; prepara="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq systemd systemd-sysv curl ca-certificates >/dev/null" ;;
    *) arquivo="BotRoom-linux-x86_64.rpm"; prepara="dnf install -y -q systemd curl >/dev/null" ;;
esac

antigos="$(mktemp -d)"
trap 'docker rm -f "$nome" >/dev/null 2>&1 || true; rm -rf "$antigos"' EXIT
curl -fsSL -o "$(caminho "$antigos")/$arquivo" "$base/$arquivo"

echo "==> $imagem"
docker run -d -t --name "$nome" --privileged -e container=docker \
    -v "$(caminho "$novos"):/novos:ro" -v "$(caminho "$antigos"):/antigos:ro" -v "$(caminho "$aqui"):/testes:ro" \
    "$imagem" sh -c "for n in 1 2 3 4 5; do if $prepara; then exec /sbin/init; fi; echo preparo falhou, tentativa \$n; sleep 20; done; exit 1" >/dev/null

for _ in $(seq 1 180); do
    estado="$(docker exec "$nome" systemctl is-system-running 2>/dev/null || true)"
    case "$estado" in running | degraded) break ;; esac
    sleep 2
done
if [ "$(docker inspect -f '{{.State.Running}}' "$nome" 2>/dev/null)" != "true" ]; then
    echo "FALHA: o contêiner de $imagem não ficou no ar"
    docker logs --tail 40 "$nome" 2>&1 || true
    exit 1
fi
echo "systemd: ${estado:-não subiu}"
docker exec "$nome" bash /testes/ciclo.sh "/novos/$arquivo" "/antigos/$arquivo"
