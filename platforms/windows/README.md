# BotRoom no Windows

## Gerar o instalador

Requisitos: Rust (stable, alvo `x86_64-pc-windows-msvc`), Node 20 ou mais novo e as ferramentas de build do Visual Studio.

```powershell
powershell -ExecutionPolicy Bypass -File platforms\windows\build.ps1
```

O script constrói a interface, o hub e o painel desktop, e deixa o resultado em `dist\windows\BotRoom-Setup.exe`, mostrando tamanho e SHA-256. Na primeira vez o empacotador baixa o NSIS sozinho.

O instalador não é assinado. O Windows mostra o aviso do SmartScreen: clique em **Mais informações** e depois em **Executar assim mesmo**.

## O que a instalação faz

| Item | Onde |
| --- | --- |
| Programa (painel `BotRoom.exe` e servidor `botroom-hub.exe`) | `C:\Program Files\BotRoom` |
| Dados (banco, ícones, `panel.secret`, `hub.json`, `logs\hub.log`) | `C:\ProgramData\BotRoom` |
| Serviço | `BotRoom`, conta LocalSystem, início automático |
| Firewall | regra de entrada `BotRoom (Tailscale)`, TCP na porta do hub, só para `100.64.0.0/10` e `fd7a:115c:a1e0::/48` |
| Atalhos | menu Iniciar e, se marcado, área de trabalho |

Ao terminar, o painel abre no assistente de 3 passos. O painel entra sem pedir senha na conta do Windows que instalou; em outra conta do mesmo computador ele pede a senha do painel.

Instalar de novo por cima mantém salas, mensagens, senha e bots.

## Desinstalar

Use **Aplicativos instalados** no Windows. O desinstalador pergunta se deve apagar também as salas, mensagens e configurações. Respondendo **Não**, a pasta `C:\ProgramData\BotRoom` fica e uma reinstalação traz tudo de volta. O serviço e a regra de firewall são sempre removidos.

## Controlar o serviço à mão

Num terminal aberto como administrador, dentro de `C:\Program Files\BotRoom`:

| Comando | O que faz |
| --- | --- |
| `botroom-hub service status` | Mostra `running`, `stopped` ou `not-installed`. Não exige administrador. |
| `botroom-hub service stop` / `start` | Para ou inicia o serviço. |
| `botroom-hub service install --port 8790` | Reinstala o serviço em outra porta e refaz a regra de firewall. |
| `botroom-hub service uninstall` | Remove o serviço e a regra. Com `--purge-data`, apaga também os dados. |

## Se algo der errado

| Sintoma | O que conferir |
| --- | --- |
| O painel mostra "O servidor do BotRoom não está respondendo" | Abra **Serviços**, encontre **BotRoom** e inicie. Se ele para em seguida, veja `C:\ProgramData\BotRoom\logs\hub.log`. |
| O instalador avisa que o serviço não iniciou | Em geral outro programa usa a porta `8780`. Reinstale o serviço em outra porta com `botroom-hub service install --port <n>`. |
| O assistente fica vermelho em "Rede" | O Tailscale não está instalado, está desligado ou sem conta. A própria tela diz qual é o caso e o que fazer; ela se atualiza sozinha. |
| Um bot em outra máquina não alcança o hub | No passo "Servidor" do assistente, confira "Porta liberada para o Tailscale" e "Alcançável pelo endereço da rede". |
| O painel pede senha em vez de entrar direto | A conta do Windows em uso não é a que instalou. Use a senha do painel. |
