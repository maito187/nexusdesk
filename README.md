# NexusDesk

Aplicación de escritorio remoto para Windows, escrita en Rust + Tauri 2 y React/TypeScript. **Versión inicial LAN 0.1.0 en desarrollo. No es todavía la implementación completa ni una versión profesional validada.**

Se implementaron rutas reales de red cifrada, captura de escritorio, entrada mediante Windows, consentimiento por sesión, portapapeles de texto, intercambio limitado de archivos e historial SQLite. No hay datos de demostración ni estadísticas simuladas. Consultar el informe de pruebas para distinguir código implementado de funcionalidad validada.

- [Manual de usuario](docs/USER_GUIDE.md)
- [Compilación y distribución](docs/BUILD.md)
- [Arquitectura y fuentes técnicas](docs/ARCHITECTURE.md)
- [Estado de cada funcionalidad](docs/STATUS.md)
- [Seguridad y limitaciones](docs/SECURITY.md)
- [Pruebas y rendimiento](docs/VALIDATION.md)

## Inicio rápido para desarrollo

```powershell
. .\scripts\env.ps1
npm.cmd ci
npm.cmd run desktop
```

Inicia el receptor, comparte su IP y código y acepta la solicitud en el propio equipo receptor. El código se consume al autenticar. El ID local todavía no resuelve direcciones. Puerto TCP 47990. WebView2 es necesario.

## Alcance pendiente

WebRTC, identidad global, señalización/relay, Docker, WGC/DXGI, H.264/H.265/AV1 por hardware, bloqueo seguro de entrada local, acceso desatendido, múltiples sesiones, transferencias de carpetas y validación entre dos computadoras. No se ocultan estas carencias tras controles decorativos.

Licencia Apache-2.0 para el código original. Las dependencias conservan sus propias licencias. No se requiere ninguna suscripción ni servidor comercial para la conexión LAN.
