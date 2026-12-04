$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if (!(Test-Path 'target\release\NexusDesk.exe')) { throw 'Primero compila la distribución con npm run bundle.' }
    New-Item -ItemType Directory -Force artifacts\portable | Out-Null
    Copy-Item -LiteralPath target\release\NexusDesk.exe -Destination artifacts\NexusDesk.exe
    $setupExe = Get-Item 'target\release\bundle\nsis\*_x64-setup.exe' | Select-Object -First 1
    if (!$setupExe) { throw 'No se encontró el instalador NSIS generado.' }
    Copy-Item -LiteralPath $setupExe.FullName -Destination artifacts\NexusDesk-Setup.exe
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
