# Matriz de alcance

| Área | Implementación inicial | Pendiente |
|---|---|---|
| Escritorio nativo | Tauri 2, React, TypeScript, tema oscuro, controles de ventana nativos | Comparación con captura no adjuntada |
| Equipos | Historial SQLite, favoritos, búsqueda, renombrar/eliminar, lista/cuadrícula | Descubrimiento LAN, contactos, estado online remoto |
| Acceso | IP literal LAN/Tailscale, secreto de un uso y aceptación local | ID global, reconexión, varias sesiones, acceso desatendido |
| Pantalla | Captura de monitor principal, JPEG CPU, límite 1600×900 | WGC/DXGI, selección de monitor, resolución remota, vídeo hardware |
| Entrada | SendInput para teclas permitidas, ratón y rueda | Matrices de distribución de teclado y recuperación exhaustivas |
| Entrada local | Siempre disponible; botón para detener receptor | Bloqueo temporal: NO implementado |
| Archivos | Enviar/recibir buzón, SHA-256, sin sobrescritura, máximo 1 MiB | Carpetas, streaming, progreso, pausa/reanudación y cancelación independiente |
| Portapapeles | Texto bajo permiso y acción manual | Sincronización y formatos enriquecidos |
| Red | Noise/TCP directo | WebRTC, señalización, identidad y relay; Docker Compose funcional |
| Rendimiento | FPS, bytes JPEG y tiempo captura+ida/vuelta medidos | 30/60/120 FPS, GPU/CPU%, pérdida de frames, bitrate adaptativo y perfiles |
| Distribución | Scripts de build, NSIS y empaquetado sin instalación | Firma y validación en segundo equipo limpio |

Los cinco perfiles de calidad y los controles avanzados no se presentan como botones activos. No hay dispositivos ni estadísticas de ejemplo.

El criterio final de la solicitud requiere dos computadoras autorizadas, pantalla, entrada, archivos y desconexión, además de pruebas del bloqueo local. No puede darse por cumplido mediante pruebas de loopback en una sola máquina.
