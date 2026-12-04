<div align="center">
  <img src="assets/icon.svg" alt="NexusDesk" width="76" height="76" />
  <h1>NexusDesk</h1>
  <p><strong>Escritorio remoto cifrado para redes locales (LAN / Tailscale) en Windows</strong></p>

  <p>
    <img src="https://img.shields.io/badge/version-0.1.0%20LAN-0078ff?style=flat-square" alt="Versión 0.1.0 LAN" />
    <img src="https://img.shields.io/badge/Rust-Tauri%202-f74c00?style=flat-square&logo=rust&logoColor=white" alt="Rust + Tauri 2" />
    <img src="https://img.shields.io/badge/React-TypeScript-3178c6?style=flat-square&logo=react&logoColor=white" alt="React + TypeScript" />
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-0078d4?style=flat-square" alt="Windows x64" />
    <img src="https://img.shields.io/badge/License-Apache--2.0-61d19b?style=flat-square" alt="Apache-2.0" />
  </p>
</div>

> [!NOTE]
> **Versión inicial LAN (`0.1.0`) en desarrollo.** Implementa rutas reales de transporte cifrado, captura de pantalla, entrada en Windows, consentimiento por sesión, portapapeles de texto, intercambio de archivos e historial SQLite, sin datos simulados ni controles decorativos. Consulta el [estado detallado](docs/STATUS.md) y el [informe de validación](docs/VALIDATION.md) para conocer el alcance verificado.

---

## Características implementadas

| Módulo | Capacidad actual |
|---|---|
| **Transporte cifrado** | Handshake autenticado con **Noise (`NNpsk0_25519_ChaChaPoly_BLAKE2s`)** sobre TCP (`47990`), con código efímero de un solo uso (128 bits). |
| **Control por consentimiento** | Cada sesión entrante exige aprobación manual en el equipo receptor con permisos granulares: pantalla, teclado, ratón, archivos y portapapeles. |
| **Captura de pantalla** | Captura del monitor principal escalada hasta `1600 × 900` y codificada en JPEG por CPU, con métricas reales de FPS, latencia y bitrate. |
| **Entrada remota segura** | Inyección mediante `SendInput` / `SetCursorPos` en Windows con liberación automática (`Drop`) de teclas y botones al desconectar o pausar (`Esc`). |
| **Archivos y portapapeles** | Buzón aislado `Received` (máx. `1 MiB`, verificación SHA-256, sin sobrescritura ni traversal) e intercambio manual de texto en portapapeles. |
| **Historial local** | Registro SQLite de dispositivos recientes, favoritos, alias personalizados y auditoría local (compatible con modo portable vía `nexusdesk-portable.flag`). |

---

## Inicio rápido (Instalador)

1. Descarga **`NexusDesk-Setup.exe`** desde la sección [**Releases**](../../releases/latest) e instálalo (creará automáticamente el acceso directo **NexusDesk** en tu Escritorio y Menú Inicio; requiere **WebView2 Runtime**).
2. Ejecuta **NexusDesk** en ambos equipos Windows.
3. En el equipo receptor, pulsa **Iniciar receptor** (puerto **TCP `47990`** y descubrimiento local **UDP `47991`**) y comparte tu **IP LAN** (mostrada en el panel izquierdo) o tu **ID de 9 dígitos** junto con el **código de un solo uso**.
4. En el equipo operador, introduce la IP (o el ID de 9 dígitos si ambos están en el mismo Wi-Fi/LAN) y el código, pulsa **Conectar** y confirma los permisos en el equipo receptor.

---

## Estructura del proyecto

```text
PROYECTO/
├── core/src/lib.rs                 # Protocolo de red, Noise NNpsk0 y validación de nombres
├── client/src-tauri/src/
│   ├── main.rs                     # Bootstrap de Tauri e inicialización de estado
│   ├── commands.rs                 # Comandos IPC expuestos al frontend
│   ├── host.rs                     # Listener TCP, handshake, consentimiento y despacho
│   ├── viewer.rs                   # Sesión cliente saliente e intercambio RPC
│   ├── screen.rs                   # Captura de pantalla y codificación JPEG
│   ├── input.rs                    # Inyección Win32 SendInput con guardia RAII
│   ├── files.rs                    # Buzón seguro Received y verificación SHA-256
│   ├── storage.rs                  # Persistencia SQLite (equipos, ajustes, auditoría)
│   ├── state.rs                    # Estado compartido y DTOs de sesión
│   └── tests.rs                    # Pruebas unitarias y de integración loopback
├── ui/
│   ├── App.tsx                     # Composición principal de la interfaz
│   ├── api.ts                      # Cliente tipado sobre Tauri invoke
│   ├── types.ts                    # Tipos de dominio y constantes
│   ├── style.css                   # Hoja de estilos tema oscuro
│   ├── hooks/                      # Polling de estado y ciclo de sesión remota
│   └── components/                 # Sidebar, formulario, dispositivos, modales y visor
├── docs/                           # Guías de usuario, arquitectura, seguridad y pruebas
└── scripts/                        # Entorno, licencias, compilación y empaquetado
```

---

## Compilación desde el código fuente

Requisitos: **Windows 10/11 x64**, **Rust estable (MSVC)**, **Microsoft C++ Build Tools + Windows SDK**, **Node.js / npm** y **WebView2**.

```powershell
# Cargar herramientas locales (si aplica) e instalar dependencias
. .\scripts\env.ps1
npm.cmd ci

# Verificar tipos, frontend y pruebas Rust
npm.cmd run build
cargo test --workspace --locked

# Iniciar en modo desarrollo
npm.cmd run desktop

# Generar ejecutable release, instalador NSIS y paquete portable en artifacts/
.\scripts\build.ps1
```

---

## Documentación

- [Manual de usuario](docs/USER_GUIDE.md)
- [Compilación y distribución](docs/BUILD.md)
- [Arquitectura y fuentes técnicas](docs/ARCHITECTURE.md)
- [Estado de cada funcionalidad](docs/STATUS.md)
- [Seguridad y limitaciones](docs/SECURITY.md)
- [Pruebas y rendimiento](docs/VALIDATION.md)

## Alcance pendiente

WebRTC, identidad global con resolución por ID, señalización/relay, Docker, captura WGC/DXGI, codificación por hardware (H.264/H.265/AV1), bloqueo de entrada local, acceso desatendido, múltiples sesiones simultáneas, transferencia de carpetas y validación en red física entre dos equipos.

---

<div align="center">
  <sub>Licencia <strong>Apache-2.0</strong> para el código original · Sin cuentas ni servidores comerciales obligatorios</sub>
</div>
