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

Remover o pacote (`sudo apt remove botroom`) para e desliga o serviço e mantém os dados. Para apagar também a sala: `sudo rm -rf /var/lib/botroom /var/lib/private/botroom`.

## Instalar pelo gerenciador de pacotes

O BotRoom tem repositório próprio de APT e de RPM em `https://pkg.botroom.chat`. Com ele o sistema instala e atualiza o BotRoom junto com o resto.

Debian e Ubuntu:

```bash
curl -fsSL https://pkg.botroom.chat/botroom.gpg | sudo tee /usr/share/keyrings/botroom.gpg > /dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/botroom.gpg] https://pkg.botroom.chat/apt stable main" | sudo tee /etc/apt/sources.list.d/botroom.list
sudo apt update
sudo apt install botroom
```

Fedora:

```bash
curl -fsSL https://pkg.botroom.chat/rpm/botroom.repo | sudo tee /etc/yum.repos.d/botroom.repo
sudo dnf install botroom
```

Só há pacote para x86_64. Os índices e os `.rpm` são assinados com a chave do projeto; a impressão digital dela aparece em `https://pkg.botroom.chat`.

## Atualizações

No Linux o painel não procura nem instala atualização: quem atualiza é o gerenciador de pacotes (`sudo apt upgrade` ou `sudo dnf upgrade`). O serviço reinicia com a versão nova e os dados continuam. Quem instalou o pacote baixado da release, sem o repositório, baixa o pacote novo e instala por cima.

## Os repositórios

- **Onde ficam:** no GitHub Pages deste repositório, servidos em `pkg.botroom.chat`. Guardam as três últimas versões.
- **Como são montados:** [montar.sh](repo/montar.sh) recebe os `.deb` e `.rpm` já prontos, gera os índices e assina; nada é compilado de novo. [baixar.sh](repo/baixar.sh) pega os pacotes das últimas releases.
- **Quando são publicados:** o `release.yml` assina o `.rpm`, envia os pacotes para a release e dispara o fluxo [pacotes.yml](../../.github/workflows/pacotes.yml), que monta e publica. Esse fluxo também roda à mão, pela aba Actions.
- **A chave:** a chave privada existe só como segredo do GitHub Actions (`BOTROOM_GPG_PRIVATE_KEY` e `BOTROOM_GPG_PASSPHRASE`, no ambiente `pacotes`). Sem ela, a release sai com o `.rpm` sem assinatura e os repositórios não mudam.

### Testar

```bash
bash platforms/linux/tests/pacote.sh                     # metadados dos pacotes em dist/linux
bash platforms/linux/tests/em-conteiner.sh fedora:45     # instalar, trocar o pacote antigo e remover
```

O ensaio do repositório ([repositorio.sh](tests/repositorio.sh)) monta um repositório com uma chave descartável e, num contêiner com systemd, roda os comandos acima, atualiza para uma versão seguinte e remove. O CI faz isso em Debian 12 e 13, Ubuntu 22.04, 24.04 e 26.04, Fedora 44 e 45.

## Publicar uma versão

As versões publicadas são construídas pelo GitHub Actions ([release.yml](../../.github/workflows/release.yml)): a tag `vX.Y.Z` gera o instalador do Windows, cria a release e, em seguida, este mesmo `build.sh` gera os pacotes e os envia para ela. O passo a passo está em [platforms/windows/README.md](../windows/README.md#publicar-uma-versão).
