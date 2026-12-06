# Sobe o hub e a interface em modo de desenvolvimento.
# Uso: powershell -File scripts\dev.ps1
$root = Split-Path -Parent $PSScriptRoot
$hub = Start-Process -PassThru -NoNewWindow -WorkingDirectory $root cargo -ArgumentList 'run','-p','botroom-hub','--','run','--data-dir','./data'
try {
  Set-Location (Join-Path $root 'ui')
  npm run dev
} finally {
  if ($hub -and -not $hub.HasExited) { Stop-Process -Id $hub.Id -Force }
}
