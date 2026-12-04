# Validación y rendimiento

Fecha de la ejecución: 4 de diciembre de 2026. Entorno Windows x64, versión del kernel reportada 10.0.26300. Rust 1.100.1 MSVC; Node de compilación 24.11.1. No se dispone de un segundo equipo autorizado en esta sesión.

## Resultados observados

- TypeScript y Vite: compilación correcta de la interfaz.
- `cargo test --workspace --locked`: 9 pruebas aprobadas, 0 fallidas, 1 prueba de escritorio interactivo omitida por defecto.
- Prueba interactiva de captura ejecutada aparte: aprobada tanto en debug como en release. Se capturó el monitor real y se decodificó el JPEG; no se guardó el contenido de la pantalla.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: aprobado en la revisión inicial.
- Compilación nativa de debug y release: correctas. Generación NSIS: correcta.
- Apertura de la versión release: ventana nativa, datos de SQLite y panel de configuración visibles. Se observó un desbordamiento vertical y se corrigió para mantener el pie accesible.
- El servidor Vite de desarrollo anunció disponibilidad, pero las conexiones HTTP locales expiraron en este entorno. La distribución release usa recursos incorporados y abrió correctamente sin ese servidor; el flujo `npm run desktop` requiere verificar ese problema si se continúa desarrollando aquí.
- `npm install`: auditoría automática reportó 0 vulnerabilidades en el conjunto npm instalado. No equivale a una auditoría completa de Rust ni del producto.

Las pruebas cubren: código incorrecto, código de longitud inválida, transporte con varios registros cifrados, nombres que intentan escapar del buzón, permisos inicialmente denegados, validación de cada permiso en el receptor, integridad de archivos y no sobrescritura, consentimiento programático de prueba, envío/recepción de archivo por TCP loopback cifrado y limpieza al abortar una solicitud pendiente.

La prueba de consentimiento utiliza un canal interno del fixture: no representa una validación de aceptación humana en dos máquinas. No se inyectaron teclas ni clics remotos sobre aplicaciones del usuario para atribuirles una prueba completa de control.

## Mediciones, sin extrapolaciones

| Compilación | Resolución | JPEG | Captura + reducción + codificación |
|---|---|---|---|
| Debug | 1600×900 | 175.053 bytes | 1.325 ms |
| Release | 1600×900 | 162.212 bytes | 107 ms |

Una muestra por configuración, contenidos de pantalla distintos; no es una comparación controlada ni un benchmark sostenido. No incluye red, transporte JSON, decodificación ni presentación. No se prometen 30/60/120 FPS. El visor solicita como máximo aproximadamente 8 fotogramas/s en el MVP y reduce la frecuencia si una operación tarda más. No se han medido CPU%, GPU%, RAM sostenida ni latencia con dos equipos.

## Pruebas de aceptación pendientes

1. Dos computadoras Windows 10/11: aceptar/rechazar, visualizar pantalla, entrada, portapapeles y archivos.
2. Teclas, clic izquierdo/derecho, rueda, distribución de teclado, DPI y pérdida de foco.
3. Cortar red durante tecla/botón pulsado, cerrar operador/receptor y comprobar liberación local.
4. Firewall, Wi-Fi, Ethernet, Tailscale, paquetes perdidos y reconexión (aún no implementada).
5. Ejecutable portable e instalador en una máquina limpia con/sin WebView2.
6. El bloqueo temporal local no existe: ninguna de sus pruebas de recuperación puede declararse aprobada.
7. Auditoría criptográfica/protocolo, dependencias, licencias y pruebas de carga/DoS antes de exponer servicios a Internet.

El criterio de finalización del encargo completo sigue pendiente.
