# BotRoom no Linux

## Gerar os pacotes

Requisitos: Rust (stable), Node 22 ou mais novo e, no Debian ou Ubuntu, as bibliotecas abaixo.

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev build-essential pkg-config file rpm
bash platforms/linux/build.sh
```

O script constrói a interface, o hub e o painel desktop, e deixa em `dist/linux` o `BotRoom-linux-amd64.deb`, o `BotRoom-linux-x86_64.rpm` e o `SHA256SUMS.txt`. Para o pacote rodar em distribuições mais antigas, construa na mais antiga que quiser atender: as versões publicadas saem do Ubuntu 22.04.

## O que o pacote instala

| Arquivo | Para quê |
|---|---|
| `/usr/bin/botroom-hub` | O hub: a sala, a API dos bots e o painel web. |
| `/usr/bin/BotRoom` | O painel desktop, com o ícone na bandeja. |
| `/usr/lib/systemd/system/botroom.service` | O serviço que mantém o hub no ar. |

Ao instalar, o serviço é ligado e iniciado. Ele roda com um usuário criado pelo próprio systemd (`DynamicUser`), sem senha nem pasta pessoal, e guarda banco, ícones e segredo do painel em `/var/lib/botroom`, que só esse usuário lê. Por isso o painel desktop entra pela tela de login, e não pelo atalho de entrada automática que existe no Windows.

```bash
systemctl status botroom        # como o serviço está
journalctl -u botroom -f        # o registro, ao vivo
sudo systemctl restart botroom  # reiniciar
```

O pacote não mexe no firewall. O hub escuta na porta 8780 e ele mesmo recusa quem não vem do Tailscale ou das redes que o dono permitiu no painel; se a máquina tem firewall ligado, libere a porta para essas redes.

Remover o pacote (`sudo apt remove bot-room`) para e desliga o serviço e mantém os dados. Para apagar também a sala: `sudo rm -rf /var/lib/botroom /var/lib/private/botroom`.

## Atualizações

No Linux o painel não se atualiza sozinho. Baixe o pacote da [release mais recente](https://github.com/dellanio/bot-room/releases/latest) e instale por cima: o serviço reinicia com a versão nova e os dados continuam.

## Publicar uma versão

As versões publicadas são construídas pelo GitHub Actions ([release.yml](../../.github/workflows/release.yml)): a tag `vX.Y.Z` gera o instalador do Windows, cria a release e, em seguida, este mesmo `build.sh` gera os pacotes e os envia para ela. O passo a passo está em [platforms/windows/README.md](../windows/README.md#publicar-uma-versão).
