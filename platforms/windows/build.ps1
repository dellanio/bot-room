# Gera dist\windows\BotRoom-Setup.exe: interface, hub, painel desktop e instalador,
# assinado para a atualização automática do painel.
# Uso:  powershell -ExecutionPolicy Bypass -File platforms\windows\build.ps1
#   -Version 0.3.0   muda o número da versão antes de construir
#   -Notes "..."     texto de "O que mudou", mostrado no aviso de atualização
#   -NotesFile x.txt o mesmo texto, lido de um arquivo
# As versões publicadas saem do GitHub Actions (.github\workflows\release.yml),
# que roda este mesmo script.
param(
    [string]$Version,
    [string]$Notes = "",
    [string]$NotesFile
)
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$target = "x86_64-pc-windows-msvc"
$releases = "https://github.com/dellanio/bot-room/releases/download"
$utf8 = New-Object System.Text.UTF8Encoding($false)

function Invoke-Step([string]$What, [scriptblock]$Do) {
    Write-Host "==> $What"
    & $Do
    if ($LASTEXITCODE -ne 0) { throw "Falhou: $What (código $LASTEXITCODE)" }
}

Push-Location $root
try {
    # a versão vive num lugar só: [workspace.package] do Cargo.toml da raiz
    $manifest = Join-Path $root "Cargo.toml"
    $toml = [IO.File]::ReadAllText($manifest)
    $line = [regex]'(?m)^version = "([^"]+)"'
    if ($Version) {
        if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Versão inválida: $Version. Use o formato 1.2.3." }
        $toml = $line.Replace($toml, "version = `"$Version`"", 1)
        [IO.File]::WriteAllText($manifest, $toml, $utf8)
    }
    $Version = $line.Match($toml).Groups[1].Value
    if (-not $Version) { throw "Não achei a versão em Cargo.toml." }
    Write-Host "==> BotRoom $Version"
    if ($NotesFile) { $Notes = [IO.File]::ReadAllText((Resolve-Path $NotesFile)).Trim() }

    # A chave que assina as atualizações fica fora do repositório: no GitHub Actions
    # vem do segredo TAURI_SIGNING_PRIVATE_KEY; na máquina do dono, de um arquivo.
    $keyFile = if ($env:BOTROOM_UPDATER_KEY) { $env:BOTROOM_UPDATER_KEY } else { Join-Path $HOME ".botroom\updater.key" }
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY -and (Test-Path $keyFile)) {
        $env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($keyFile).Trim()
    }
    $signed = [bool]$env:TAURI_SIGNING_PRIVATE_KEY
    if ($signed) {
        if ($null -eq $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "" }
    } else {
        # quem só quer construir para si não precisa da chave do projeto
        Write-Warning "Sem a chave de assinatura das atualizações: o instalador sai sem o latest.json."
        $noUpdater = Join-Path ([IO.Path]::GetTempPath()) "botroom-sem-atualizador.json"
        [IO.File]::WriteAllText($noUpdater, '{"bundle":{"createUpdaterArtifacts":false}}', $utf8)
    }

    Invoke-Step "Interface (ui)" {
        Push-Location ui
        try {
            npm ci --no-audit --no-fund
            if ($LASTEXITCODE -eq 0) { npm run build }
        } finally { Pop-Location }
    }

    Invoke-Step "Hub (release)" { cargo build -p botroom-hub --release }

    # o empacotador procura o hub com o sufixo do alvo e o instala como botroom-hub.exe
    $bin = Join-Path $root "desktop\src-tauri\binaries"
    New-Item -ItemType Directory -Force $bin | Out-Null
    Copy-Item (Join-Path $root "target\release\botroom-hub.exe") (Join-Path $bin "botroom-hub-$target.exe") -Force

    Invoke-Step "Painel desktop e instalador" {
        Push-Location desktop
        try {
            npm ci --no-audit --no-fund
            if ($LASTEXITCODE -eq 0) {
                if ($signed) { npx tauri build } else { npx tauri build --config $noUpdater }
            }
        } finally { Pop-Location }
    }

    $made = Get-ChildItem (Join-Path $root "target\release\bundle\nsis\*-setup.exe") |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $made) { throw "O empacotador não gerou o instalador." }
    $out = Join-Path $root "dist\windows"
    New-Item -ItemType Directory -Force $out | Out-Null
    $setup = Join-Path $out "BotRoom-Setup.exe"
    Copy-Item $made.FullName $setup -Force

    # o que o painel instalado consulta: versão, assinatura e onde baixar
    $latest = Join-Path $out "latest.json"
    if ($signed) {
        $sig = "$($made.FullName).sig"
        if (-not (Test-Path $sig)) { throw "O empacotador não assinou o instalador." }
        $info = [ordered]@{
            version   = $Version
            notes     = $Notes
            pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
            platforms = [ordered]@{
                "windows-x86_64" = [ordered]@{
                    signature = [IO.File]::ReadAllText($sig).Trim()
                    url       = "$releases/v$Version/BotRoom-Setup.exe"
                }
            }
        }
        [IO.File]::WriteAllText($latest, ($info | ConvertTo-Json -Depth 5), $utf8)
    } elseif (Test-Path $latest) {
        Remove-Item $latest -Force
    }

    $size = [math]::Round((Get-Item $setup).Length / 1MB, 1)
    $hash = (Get-FileHash $setup -Algorithm SHA256).Hash
    Write-Host ""
    Write-Host "Versão:     $Version"
    Write-Host "Instalador: $setup"
    Write-Host "Tamanho:    $size MB"
    Write-Host "SHA-256:    $hash"
    if ($signed) { Write-Host "Aviso:      $latest" }
} finally {
    Pop-Location
}
