#!/usr/bin/env bash
# Monta os repositórios de APT e de RPM a partir de pacotes já prontos, sem
# compilar nada: copia os .deb e .rpm, gera os índices e assina.
# Uso:  BOTROOM_GPG_KEY=... bash platforms/linux/repo/montar.sh <pasta dos pacotes> <pasta de saída>
#   BOTROOM_REPO_URL  endereço público do repositório (padrão: https://pkg.botroom.chat)
# Precisa de: gpg, apt-ftparchive (apt-utils), dpkg-deb, rpm e createrepo_c.
# Os .rpm precisam chegar assinados (assinar-rpm.sh); os .deb são cobertos pela
# assinatura do índice do APT.
set -euo pipefail
source "$(dirname "$0")/gpg.sh"
pacotes="$(cd "$1" && pwd)"
mkdir -p "$2"
saida="$(cd "$2" && pwd)"
url="${BOTROOM_REPO_URL:-https://pkg.botroom.chat}"
url="${url%/}"

rm -rf "$saida/apt" "$saida/rpm"
mkdir -p "$saida/apt/dists/stable/main/binary-amd64" "$saida/rpm"

echo "==> Chave pública"
gpg --batch --yes --export "$BOTROOM_GPG_KEY" >"$saida/botroom.gpg"
gpg --batch --yes --armor --export "$BOTROOM_GPG_KEY" >"$saida/botroom.asc"
[ -s "$saida/botroom.gpg" ] || { echo "a chave $BOTROOM_GPG_KEY não está no chaveiro"; exit 1; }

echo "==> APT"
shopt -s nullglob
for deb in "$pacotes"/*.deb; do
    nome="$(dpkg-deb -f "$deb" Package)"
    versao="$(dpkg-deb -f "$deb" Version)"
    arq="$(dpkg-deb -f "$deb" Architecture)"
    destino="$saida/apt/pool/main/${nome:0:1}/$nome"
    mkdir -p "$destino"
    cp "$deb" "$destino/${nome}_${versao}_${arq}.deb"
    echo "    ${nome}_${versao}_${arq}.deb"
done
(
    cd "$saida/apt"
    [ -d pool ] || { echo "nenhum .deb em $pacotes"; exit 1; }
    apt-ftparchive packages pool >dists/stable/main/binary-amd64/Packages
    gzip -9 -k -f dists/stable/main/binary-amd64/Packages
    apt-ftparchive \
        -o APT::FTPArchive::Release::Origin=BotRoom \
        -o APT::FTPArchive::Release::Label=BotRoom \
        -o APT::FTPArchive::Release::Suite=stable \
        -o APT::FTPArchive::Release::Codename=stable \
        -o APT::FTPArchive::Release::Architectures=amd64 \
        -o APT::FTPArchive::Release::Components=main \
        release dists/stable >"$saida/Release.novo"
    mv "$saida/Release.novo" dists/stable/Release
    assina --clearsign -o dists/stable/InRelease dists/stable/Release
    assina --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
)

echo "==> RPM"
achou=0
for rpm in "$pacotes"/*.rpm; do
    rpm_assinado "$rpm" || { echo "o pacote $rpm está sem assinatura: rode assinar-rpm.sh antes"; exit 1; }
    nome="$(rpm -qp --qf '%{NAME}-%{VERSION}-%{RELEASE}.%{ARCH}.rpm' "$rpm" 2>/dev/null)"
    cp "$rpm" "$saida/rpm/$nome"
    echo "    $nome"
    achou=1
done
[ "$achou" = 1 ] || { echo "nenhum .rpm em $pacotes"; exit 1; }
createrepo_c --quiet "$saida/rpm"
assina --armor --detach-sign -o "$saida/rpm/repodata/repomd.xml.asc" "$saida/rpm/repodata/repomd.xml"
cat >"$saida/rpm/botroom.repo" <<REPO
[botroom]
name=BotRoom
baseurl=$url/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$url/botroom.asc
REPO

echo "==> Página"
impressao="$(gpg --batch --with-colons --fingerprint "$BOTROOM_GPG_KEY" | awk -F: '$1 == "fpr" { print $10; exit }')"
cat >"$saida/index.html" <<HTML
<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BotRoom packages</title>
<style>body{font:16px/1.5 system-ui,sans-serif;max-width:46rem;margin:3rem auto;padding:0 1rem}pre{background:#f3f3f5;padding:1rem;overflow:auto;border-radius:6px}</style>
<h1>BotRoom packages for Linux</h1>
<p>APT and RPM repositories for <a href="https://botroom.chat">BotRoom</a>. Source: <a href="https://github.com/dellanio/bot-room">github.com/dellanio/bot-room</a>.</p>
<h2>Debian and Ubuntu</h2>
<pre>curl -fsSL $url/botroom.gpg | sudo tee /usr/share/keyrings/botroom.gpg > /dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/botroom.gpg] $url/apt stable main" | sudo tee /etc/apt/sources.list.d/botroom.list
sudo apt update
sudo apt install botroom</pre>
<h2>Fedora</h2>
<pre>curl -fsSL $url/rpm/botroom.repo | sudo tee /etc/yum.repos.d/botroom.repo
sudo dnf install botroom</pre>
<p>Signing key fingerprint: <code>$impressao</code></p>
</html>
HTML
touch "$saida/.nojekyll"
echo "Repositórios prontos em $saida (endereço: $url, chave $impressao)"
