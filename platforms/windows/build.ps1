# Gera dist\windows\BotRoom-Setup.exe: interface, hub, painel desktop e instalador.
# Uso:  powershell -ExecutionPolicy Bypass -File platforms\windows\build.ps1
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$target = "x86_64-pc-windows-msvc"

function Invoke-Step([string]$What, [scriptblock]$Do) {
    Write-Host "==> $What"
    & $Do
    if ($LASTEXITCODE -ne 0) { throw "Falhou: $What (código $LASTEXITCODE)" }
}

Push-Location $root
try {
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
            if ($LASTEXITCODE -eq 0) { npx tauri build }
        } finally { Pop-Location }
    }

    $made = Get-ChildItem (Join-Path $root "target\release\bundle\nsis\*-setup.exe") |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $made) { throw "O empacotador não gerou o instalador." }
    $out = Join-Path $root "dist\windows"
    New-Item -ItemType Directory -Force $out | Out-Null
    $setup = Join-Path $out "BotRoom-Setup.exe"
    Copy-Item $made.FullName $setup -Force

    $size = [math]::Round((Get-Item $setup).Length / 1MB, 1)
    $hash = (Get-FileHash $setup -Algorithm SHA256).Hash
    Write-Host ""
    Write-Host "Instalador: $setup"
    Write-Host "Tamanho:    $size MB"
    Write-Host "SHA-256:    $hash"
} finally {
    Pop-Location
}
