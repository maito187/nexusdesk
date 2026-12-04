$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\env.ps1"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    npm.cmd ci
    if ($LASTEXITCODE -ne 0) { throw 'npm ci falló' }
    cargo test --workspace --locked
    if ($LASTEXITCODE -ne 0) { throw 'Las pruebas Rust fallaron' }
    npm.cmd run bundle
    if ($LASTEXITCODE -ne 0) { throw 'La compilación Tauri falló' }
    & "$PSScriptRoot\package.ps1"
} finally { Pop-Location }
