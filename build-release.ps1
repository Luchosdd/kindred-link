$ErrorActionPreference = 'Stop'

# Sanear comilla doble suelta si existe en PATH de Windows (para que rustc encuentre llvm-mingw)
$env:PATH = $env:PATH.Replace('"', '')

Write-Host "=== 1/4 Verificando y compilando Wolf (PWA) ==="
Push-Location "wolf"
try {
    npm run typecheck
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    npm run test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    npm run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

Write-Host "=== 2/4 Deteniendo lamb.exe en ejecución (si existe) ==="
Stop-Process -Name lamb -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Write-Host "=== 3/4 Tests y Clippy de Lamb (Rust) ==="
Push-Location "lamb"
try {
    cargo test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo clippy --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "=== 4/4 Compilando lamb.exe portable (--release con Wolf embebido) ==="
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $exe = Get-Item "target\release\lamb.exe"
    Write-Host ("`nBuild completado: {0} ({1:N2} MB)" -f $exe.FullName, ($exe.Length / 1MB))
} finally {
    Pop-Location
}
