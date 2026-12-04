# Arquitectura de NexusDesk 0.1.0

Esta entrega es una implementación inicial LAN, no el producto completo descrito en la solicitud.

## Módulos reales

- `ui/`: React, TypeScript, Tailwind y CSS; IPC Tauri. No depende de un sitio web remoto.
- `client/src-tauri/`: proceso nativo, ciclo de vida del receptor, consentimiento, captura, archivos, portapapeles y SQLite.
- `client/src-tauri/src/input.rs`: SendInput, coordenadas del monitor principal y liberación RAII de teclas y botones inyectados.
- `core/`: esquema de mensajes, validación y transporte Noise sobre TCP asíncrono Tokio.
- `scripts/`: entorno y distribución Windows.

La separación de captura, codificación, SQLite y archivos en crates propios se reserva para cuando sus interfaces se estabilicen; no hay directorios vacíos que aparenten implementaciones inexistentes.

## Flujo LAN

1. El receptor inicia manualmente el listener TCP 47990. No se instala un servicio ni una regla de firewall automáticamente.
2. El usuario comunica IP y código aleatorio de 128 bits mediante un canal de confianza.
3. Noise NNpsk0 autentica la posesión del secreto y negocia claves efímeras X25519. ChaCha20-Poly1305 protege los mensajes. La identidad nominal del operador es declarativa, no una identidad certificada.
4. Tras autenticar se consume y regenera el código. Se solicita consentimiento en el receptor durante 60 segundos.
5. Los permisos se aplican en el backend a cada petición. El control nunca depende únicamente de un botón deshabilitado.
6. El visor solicita fotogramas JPEG. Solo existe una petición pendiente de transporte por conexión, con contrapresión. Teclado, ratón y archivos usan el mismo canal cifrado.
7. Al desconectar o vencer el plazo de inactividad, se destruyen el canal y el guard de entrada. El receptor puede abortar la tarea desde su ventana.

El protocolo cifra también la longitud lógica del mensaje. Los registros tienen límites antes de reservar memoria; los mensajes JSON no superan 8 MiB. Los archivos se limitan a 1 MiB debido al coste de serializar bytes en JSON. No hay fallback sin cifrado.

## Decisiones y desviaciones explícitas

La versión inicial usa `screenshots` y JPEG por CPU, no Windows Graphics Capture/DXGI ni H.264. TCP directo funciona sobre una ruta IP existente: no implementa ICE, NAT traversal, WebRTC ni relay. La red Tailscale solo puede usarse si ya está configurada; NexusDesk no la administra. El ID local de nueve cifras no es un ID global garantizado ni permite resolver direcciones.

El framework Tauri 2 utiliza WebView2 y requiere herramientas MSVC para compilar en Windows. Su instalador NSIS puede comprobar/instalar WebView2. El ejecutable sin instalar también necesita WebView2.

Referencias comprobadas:

- https://v2.tauri.app/start/prerequisites/
- https://v2.tauri.app/distribute/windows-installer/
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput
- https://noiseprotocol.org/noise.html
- https://docs.rs/screenshots/0.8.10/screenshots/
- https://docs.rs/crate/webrtc/latest (evaluado, no integrado)

## Evolución requerida

Antes de Internet público: identidad persistente y verificación fuera de banda, registro autenticado de IDs sin colisiones, señalización, ICE/TURN, límites por origen, auditoría externa, gestión de confianza/revocación y tratamiento de desconexiones. Después: WGC/DXGI, Media Foundation/AMF/NVENC/QSV, negociación y medición real de códecs, pruebas con dos equipos y matrices de GPU.
