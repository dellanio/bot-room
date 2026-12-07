# BotRoom no Windows

## Gerar o instalador

Requisitos: Rust (stable, alvo `x86_64-pc-windows-msvc`), Node 20 ou mais novo e as ferramentas de build do Visual Studio.

```powershell
powershell -ExecutionPolicy Bypass -File platforms\windows\build.ps1
```

O script constrói a interface, o hub e o painel desktop, e deixa o resultado em `dist\windows\BotRoom-Setup.exe`, mostrando tamanho e SHA-256. Na primeira vez o empacotador baixa o NSIS sozinho.

O instalador não tem certificado de código. O Windows mostra o aviso do SmartScreen: clique em **Mais informações** e depois em **Executar assim mesmo**. A assinatura descrita abaixo é outra coisa: ela serve só para o painel confiar nas atualizações.

## Atualizações pelo próprio app

Na primeira vez que abre, o painel pergunta se pode procurar atualizações sozinho. Com o "sim", ele procura versão nova ao abrir e a cada seis horas, no `latest.json` da [release mais recente](https://github.com/dellanio/bot-room/releases/latest) do projeto no GitHub; sem ele, não consulta nada. A escolha fica em `%APPDATA%\com.botroom.desktop\settings.json` e muda em **Procurar atualizações sozinho**, no menu do ícone ao lado do relógio. O que é consultado está descrito em [Segurança & Privacidade](../../README.pt-BR.md#-segurança--privacidade).

Quando há versão nova, o painel pergunta; com **Atualizar agora**, baixa o instalador, confere a assinatura, instala e reabre. O servidor para por alguns segundos e o Windows pede a permissão de administrador. O item **Procurar atualização** do mesmo menu faz a procura na hora, mesmo com a automática desligada.

Só o painel do computador se atualiza assim. Quem entra pelo navegador recebe a interface nova assim que o hub é atualizado.

### Publicar uma versão

As versões publicadas são construídas pelo GitHub Actions ([release.yml](../../.github/workflows/release.yml)), não na máquina de ninguém. Uma tag `vX.Y.Z` dispara o workflow, que roda os testes, executa este mesmo `build.ps1` e cria a release com o `BotRoom-Setup.exe` e o `latest.json`.

1. Mude a versão em `Cargo.toml` (`[workspace.package]`), o único lugar onde ela vive, e faça o commit na `main`.
2. Crie a tag com o texto de "O que mudou" e envie:

```powershell
git tag -a v0.3.0 -m "O que mudou nesta versão"
```

```powershell
git push origin main v0.3.0
```

O workflow recusa uma tag que não bate com a versão do `Cargo.toml`. A mensagem da tag vira o texto da release e o "O que mudou" do aviso de atualização.

Localmente, `build.ps1 -Version 0.3.0 -Notes "..."` gera o mesmo instalador em `dist\windows`, para testar antes de publicar.

### Chave de assinatura

O `latest.json` leva a assinatura do instalador, e o painel só instala o que confere com a chave pública gravada em `desktop\src-tauri\tauri.conf.json`. A chave privada fica fora do repositório: no GitHub, no segredo `TAURI_SIGNING_PRIVATE_KEY`; na máquina do dono, em `%USERPROFILE%\.botroom\updater.key` (ou no caminho de `BOTROOM_UPDATER_KEY`). Sem a chave, o `build.ps1` ainda gera o instalador, só que sem o `latest.json`.

Guarde uma cópia dessa chave num lugar seguro. Sem ela não dá para publicar atualizações para quem já instalou: uma chave nova obriga todo mundo a reinstalar à mão.

## O que a instalação faz

| Item | Onde |
| --- | --- |
| Programa (painel `BotRoom.exe` e servidor `botroom-hub.exe`) | `C:\Program Files\BotRoom` |
| Dados (banco, ícones, `panel.secret`, `hub.json`, `lang`, `logs\hub.log`) | `C:\ProgramData\BotRoom` |
| Serviço | `BotRoom`, conta LocalSystem, início automático |
| Firewall | regra de entrada `BotRoom (Tailscale)`, TCP na porta do hub, só para `100.64.0.0/10` e `fd7a:115c:a1e0::/48` |
| Firewall, outras redes | regra de entrada `BotRoom (outras redes)`, criada só se você liberar faixas privadas em **Servidor → Redes permitidas**, e limitada a elas. O serviço cria, atualiza e apaga essa regra sozinho. |
| Atalhos | menu Iniciar e, se marcado, área de trabalho |

A primeira tela do instalador é a escolha do idioma: inglês (já marcado), português do Brasil, espanhol ou chinês simplificado. A escolha vale para o instalador, o painel, o menu do ícone ao lado do relógio e o convite entregue aos bots, e fica no arquivo `lang` da pasta de dados. Quem já tinha o BotRoom instalado continua em português. Para trocar depois, use o campo **Idioma** no começo do assistente ou na aba **Servidor**.

Ao terminar, o painel abre no assistente de 3 passos. O painel entra sem pedir senha na conta do Windows que instalou; em outra conta do mesmo computador ele pede a senha do painel.

Instalar de novo por cima mantém salas, mensagens, senha e bots.

## Desinstalar

Use **Aplicativos instalados** no Windows. O desinstalador pergunta se deve apagar também as salas, mensagens e configurações. Respondendo **Não**, a pasta `C:\ProgramData\BotRoom` fica e uma reinstalação traz tudo de volta. O serviço e as regras de firewall (`BotRoom (Tailscale)` e `BotRoom (outras redes)`) são sempre removidos.

## Controlar o serviço à mão

Num terminal aberto como administrador, dentro de `C:\Program Files\BotRoom`:

| Comando | O que faz |
| --- | --- |
| `botroom-hub service status` | Mostra `running`, `stopped` ou `not-installed`. Não exige administrador. |
| `botroom-hub service stop` / `start` | Para ou inicia o serviço. |
| `botroom-hub service install --port 8790` | Reinstala o serviço em outra porta e refaz a regra de firewall. |
| `botroom-hub service install --installer-lang 1046` | Usado pelo instalador: define o idioma de uma instalação nova pelo código do Windows (1033 inglês, 1046 português, 1034 ou 3082 espanhol, 2052 chinês). Não troca um idioma já guardado. |
| `botroom-hub service uninstall` | Remove o serviço e a regra. Com `--purge-data`, apaga também os dados. |

## Se algo der errado

| Sintoma | O que conferir |
| --- | --- |
| O painel mostra "O servidor do BotRoom não está respondendo" | Abra **Serviços**, encontre **BotRoom** e inicie. Se ele para em seguida, veja `C:\ProgramData\BotRoom\logs\hub.log`. |
| O instalador avisa que o serviço não iniciou | Em geral outro programa usa a porta `8780`. Reinstale o serviço em outra porta com `botroom-hub service install --port <n>`. |
| O assistente fica vermelho em "Rede" | O Tailscale não está instalado, está desligado ou sem conta. A própria tela diz qual é o caso e o que fazer; ela se atualiza sozinha. Para seguir sem o Tailscale, use **Usar outra rede privada** na mesma tela. |
| Um bot em outra máquina não alcança o hub | No passo "Servidor" do assistente, confira "Porta liberada para o Tailscale" e "Alcançável pelo endereço da rede". Se o bot está fora do Tailscale, confira na aba **Servidor** se a faixa dele está em **Redes permitidas**, se o endereço do convite é o desta máquina naquela rede e se "Porta liberada para as outras redes" está verde. |
| O painel pede senha em vez de entrar direto | A conta do Windows em uso não é a que instalou. Use a senha do painel. |
