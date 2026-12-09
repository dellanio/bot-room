#!/usr/bin/env bash
# Confere os metadados dos pacotes gerados, antes de instalar qualquer coisa.
# Uso:  bash platforms/linux/tests/pacote.sh [pasta dos pacotes]
set -euo pipefail
dir="${1:-dist/linux}"
deb="$dir/BotRoom-linux-amd64.deb"
rpm="$dir/BotRoom-linux-x86_64.rpm"

falhou=0
confere() { # confere "descrição" "texto" "trecho esperado"
    if grep -qF -- "$3" <<<"$2"; then echo "ok    $1"; else echo "FALHA $1: esperava \"$3\""; falhou=1; fi
}

controle="$(dpkg-deb -f "$deb")"
echo "$controle"
echo
confere "deb: nome do pacote"        "$controle" "Package: botroom"
confere "deb: substitui o bot-room"  "$controle" "Replaces: bot-room"
confere "deb: conflita com bot-room" "$controle" "Conflicts: bot-room"
confere "deb: depende do OpenSSL 3"  "$controle" "libssl3"
confere "deb: depende do WebKitGTK"  "$controle" "libwebkit2gtk-4.1-0"
confere "deb: mantenedor com e-mail" "$controle" "@"
confere "deb: página do projeto"     "$controle" "Homepage: https://botroom.chat"
if grep -qF "(none)" <<<"$controle"; then echo "FALHA deb: descrição longa vazia"; falhou=1; else echo "ok    deb: descrição longa"; fi
atalho="$(dpkg-deb --fsys-tarfile "$deb" | tar -xO --wildcards '*/usr/share/applications/*.desktop' 2>/dev/null || dpkg-deb --fsys-tarfile "$deb" | tar -xO --wildcards 'usr/share/applications/*.desktop')"
confere "deb: nome no menu de aplicativos" "$atalho" "Name=BotRoom"
arquivos="$(dpkg-deb -c "$deb")"
confere "deb: painel em /usr/bin/BotRoom" "$arquivos" "usr/bin/BotRoom"
confere "deb: hub em /usr/bin/botroom-hub" "$arquivos" "usr/bin/botroom-hub"

echo
info="$(rpm -qp --qf 'Name: %{NAME}\nURL: %{URL}\n' "$rpm")"
requer="$(rpm -qp --requires "$rpm")"
obsoleta="$(rpm -qp --obsoletes "$rpm")"
echo "$info"; echo "$requer"; echo "obsoleta: $obsoleta"
echo
confere "rpm: nome do pacote"       "$info" "Name: botroom"
confere "rpm: página do projeto"    "$info" "URL: https://botroom.chat"
confere "rpm: depende do OpenSSL 3" "$requer" "libssl.so.3()(64bit)"
confere "rpm: depende do WebKitGTK" "$requer" "libwebkit2gtk-4.1.so.0()(64bit)"
confere "rpm: substitui o bot-room" "$obsoleta" "bot-room"

exit "$falhou"
