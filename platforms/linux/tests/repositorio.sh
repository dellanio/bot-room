#!/usr/bin/env bash
# Ensaia o repositório numa distro: serve o repositório de teste numa rede do
# docker, e num contêiner com systemd adiciona o repositório, instala, troca o
# conteúdo servido pela versão seguinte, atualiza e remove.
# Uso:  bash platforms/linux/tests/repositorio.sh <imagem> <pasta com v1 e v2> <versão atual> <versão seguinte>
# A pasta vem do montar-teste.sh, montada com o endereço http://repo:8000.
set -euo pipefail
imagem="$1"
sites="$(cd "$2" && pwd)"
atual="$3"
seguinte="$4"
aqui="$(cd "$(dirname "$0")" && pwd)"
export MSYS_NO_PATHCONV=1
caminho() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else echo "$1"; fi; }
id="botroom-repo-$$"

case "$imagem" in
    debian* | ubuntu*) prepara="apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq systemd systemd-sysv curl ca-certificates >/dev/null" ;;
    *) prepara="dnf install -y -q systemd curl >/dev/null" ;;
esac
trap 'docker rm -f "$id-repo" "$id-so" >/dev/null 2>&1 || true; docker network rm "$id" >/dev/null 2>&1 || true' EXIT

echo "=================== $imagem"
docker network create "$id" >/dev/null
# o servidor entrega a pasta /atual, um link que aponta para v1 e depois para v2
docker run -d --name "$id-repo" --network "$id" --network-alias repo -v "$(caminho "$sites"):/sites:ro" \
    python:3-alpine sh -c "ln -s /sites/v1 /atual && cd / && exec python -m http.server 8000 --directory /atual" >/dev/null
# o nome "repo" vai pelo /etc/hosts: com o systemd-resolved no ar, o contêiner deixa de usar o DNS do docker
ip_repo="$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$id-repo")"
docker run -d -t --name "$id-so" --network "$id" --add-host "repo:$ip_repo" --privileged -e container=docker -v "$(caminho "$aqui"):/testes:ro" \
    "$imagem" sh -c "for n in 1 2 3 4 5; do if $prepara; then exec /sbin/init; fi; echo preparo falhou, tentativa \$n; sleep 20; done; exit 1" >/dev/null
for _ in $(seq 1 180); do
    estado="$(docker exec "$id-so" systemctl is-system-running 2>/dev/null || true)"
    case "$estado" in running | degraded) break ;; esac
    sleep 2
done
if [ "$(docker inspect -f '{{.State.Running}}' "$id-so" 2>/dev/null)" != "true" ]; then
    echo "FALHA: o contêiner de $imagem não ficou no ar"
    docker logs --tail 40 "$id-so" 2>&1 || true
    exit 1
fi

docker exec "$id-so" bash /testes/ciclo-repo.sh instalar http://repo:8000 "$atual"
docker exec "$id-repo" ln -sfn /sites/v2 /atual
docker exec "$id-so" bash /testes/ciclo-repo.sh atualizar http://repo:8000 "$seguinte"
docker exec "$id-so" bash /testes/ciclo-repo.sh remover http://repo:8000
echo "REPOSITÓRIO em $imagem: ok"
