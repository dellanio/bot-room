#!/usr/bin/env bash
# Gera dist/linux/BotRoom-linux-amd64.deb e BotRoom-linux-x86_64.rpm: interface,
# hub, painel desktop e os pacotes, com o serviço systemd do hub.
# Uso:  bash platforms/linux/build.sh
# As versões publicadas saem do GitHub Actions (.github/workflows/release.yml),
# que roda este mesmo script.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
target="$(rustc -vV | sed -n 's/^host: //p')"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
echo "==> BotRoom $version ($target)"

echo "==> Interface (ui)"
npm --prefix ui ci --no-audit --no-fund
npm --prefix ui run build

echo "==> Hub (release)"
cargo build -p botroom-hub --release

# o empacotador procura o hub com o sufixo do alvo e o instala como /usr/bin/botroom-hub
mkdir -p desktop/src-tauri/binaries
install -m 755 target/release/botroom-hub "desktop/src-tauri/binaries/botroom-hub-$target"

echo "==> Painel desktop e pacotes"
(cd desktop && npm ci --no-audit --no-fund && npx tauri build)

out="dist/linux"
rm -rf "$out"
mkdir -p "$out"
cp target/release/bundle/deb/*.deb "$out/BotRoom-linux-amd64.deb"
cp target/release/bundle/rpm/*.rpm "$out/BotRoom-linux-x86_64.rpm"

echo
echo "Versão: $version"
(cd "$out" && sha256sum BotRoom-linux-* | tee SHA256SUMS.txt)
