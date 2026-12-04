# Dot-source this file: . .\scripts\env.ps1
$projectRoot = Split-Path $PSScriptRoot -Parent
if (Test-Path "$projectRoot\.tools\cargo\bin\cargo.exe") {
    $env:CARGO_HOME = "$projectRoot\.tools\cargo"
    $env:RUSTUP_HOME = "$projectRoot\.tools\rustup"
    $env:PATH = "$projectRoot\.tools\cargo\bin;$env:PATH"
}
if (Test-Path "$projectRoot\.tools\node-v24.11.1-win-x64\npm.cmd") {
    $env:PATH = "$projectRoot\.tools\node-v24.11.1-win-x64;$env:PATH"
}
