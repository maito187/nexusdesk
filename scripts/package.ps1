$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if (!(Test-Path 'target\release\NexusDesk.exe')) { throw 'Primero compila la distribución con npm run bundle.' }
    New-Item -ItemType Directory -Force artifacts\portable | Out-Null
    Copy-Item -LiteralPath target\release\NexusDesk.exe -Destination artifacts\NexusDesk.exe
    # Use the installer that matches the version being packaged, never an older bundle left in target\.
    $version = (Get-Content -Raw client\src-tauri\tauri.conf.json | ConvertFrom-Json).version
    $setupPath = "target\release\bundle\nsis\NexusDesk_${version}_x64-setup.exe"
    if (!(Test-Path -LiteralPath $setupPath)) { throw "No se encontró el instalador NSIS de la versión $version ($setupPath)." }
    Copy-Item -LiteralPath $setupPath -Destination artifacts\NexusDesk-Setup.exe -Force
    Get-ChildItem 'target\release\bundle\nsis\*_x64-setup.exe' | Where-Object { $_.Name -ne (Split-Path $setupPath -Leaf) } | Remove-Item -Force
    Copy-Item -LiteralPath artifacts\NexusDesk.exe,README.md,LICENSE -Destination artifacts\portable
    Copy-Item -LiteralPath docs -Destination artifacts\portable -Recurse -Force
    Set-Content -LiteralPath artifacts\portable\nexusdesk-portable.flag -Value 'Store application data beside the executable.'
    Compress-Archive -LiteralPath artifacts\portable\NexusDesk.exe,artifacts\portable\nexusdesk-portable.flag,artifacts\portable\README.md,artifacts\portable\LICENSE,artifacts\portable\docs -DestinationPath artifacts\NexusDesk-Portable.zip -Force
    Compress-Archive -LiteralPath client,core,ui,assets,docs,scripts,Cargo.toml,Cargo.lock,package.json,package-lock.json,index.html,tsconfig.json,vite.config.ts,README.md,LICENSE,.gitignore -DestinationPath artifacts\NexusDesk-Source.zip -Force
    Get-FileHash -LiteralPath artifacts\NexusDesk.exe,artifacts\NexusDesk-Setup.exe,artifacts\NexusDesk-Portable.zip,artifacts\NexusDesk-Source.zip -Algorithm SHA256 | ForEach-Object {
        "$($_.Hash.ToLower())  $(Split-Path $_.Path -Leaf)"
    } | Set-Content -LiteralPath artifacts\SHA256SUMS.txt
    Get-ChildItem artifacts -File | Select-Object Name,Length
} finally { Pop-Location }
