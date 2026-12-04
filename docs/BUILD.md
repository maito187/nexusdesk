# Compilar en Windows

Requisitos: Windows 10/11 x64, Rust estable MSVC, Microsoft C++ Build Tools y Windows SDK, Node.js con npm, WebView2. No se requiere Docker para la ruta LAN.

Desde PowerShell en la raíz:

```powershell
. .\scripts\env.ps1
npm.cmd ci
npm.cmd run build
cargo test --workspace --locked
npm.cmd run desktop
```

Distribución:

```powershell
.\scripts\build.ps1
```

La compilación NSIS queda en `target/release/bundle/nsis`. El script copia el ejecutable a `artifacts/NexusDesk.exe` y crea `artifacts/NexusDesk-Portable.zip`. La compilación no firma binarios; usar un certificado propio antes de publicar una versión firmada.

La carpeta `.tools` de este entorno contiene Rust y Node locales; está excluida de Git. En otro equipo basta con instalar las herramientas normalmente. Los lockfiles deben versionarse. Nunca copiar una contraseña de acceso a archivos del repositorio ni logs.
