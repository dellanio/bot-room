#!/usr/bin/env bash
# Gera dist/macos/BotRoom-macos-<arm64|x64>.dmg: interface, hub e painel desktop.
# Uso:  bash platforms/macos/build.sh [aarch64-apple-darwin|x86_64-apple-darwin]
# Sem argumento, constrói para a arquitetura desta máquina.
# O .dmg sai sem assinatura da Apple. As versões publicadas saem do GitHub
# Actions (.github/workflows/release.yml), que roda este mesmo script.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
target="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
case "$target" in
    aarch64-apple-darwin) arch="arm64" ;;
    x86_64-apple-darwin) arch="x64" ;;
    *) echo "Alvo desconhecido: $target" >&2; exit 1 ;;
esac
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
echo "==> BotRoom $version ($target)"

echo "==> Interface (ui)"
npm --prefix ui ci --no-audit --no-fund
npm --prefix ui run build

echo "==> Hub (release)"
cargo build -p botroom-hub --release --target "$target"

# o empacotador procura o hub com o sufixo do alvo e o põe dentro do BotRoom.app
mkdir -p desktop/src-tauri/binaries
install -m 755 "target/$target/release/botroom-hub" "desktop/src-tauri/binaries/botroom-hub-$target"

echo "==> Painel desktop (.app e .dmg)"
config="$(mktemp -t botroom-macos.XXXXXX)"
cat > "$config" <<'EOF'
{
  "bundle": {
    "targets": ["app", "dmg"],
    "createUpdaterArtifacts": false,
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns"]
  }
}
EOF
(cd desktop && npm ci --no-audit --no-fund && npx tauri build --target "$target" --config "$config")
rm -f "$config"

out="dist/macos"
mkdir -p "$out"
cp "target/$target/release/bundle/dmg/"*.dmg "$out/BotRoom-macos-$arch.dmg"

echo
echo "Versão: $version"
(cd "$out" && shasum -a 256 "BotRoom-macos-$arch.dmg")
