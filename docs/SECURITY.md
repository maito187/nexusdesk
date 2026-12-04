# Seguridad y límites de la versión inicial

Implementado: código de 128 bits generado con CSPRNG, Noise con secreto compartido, código consumido al autenticar, consentimiento local, permisos denegados por defecto en el modelo, límites de tamaño y plazos de red. En la UI solo la visualización aparece preseleccionada y requiere pulsar Autorizar. Sin inicio automático, sin acceso desatendido, sin persistencia de secretos, sin telemetría y sin apertura automática del firewall.

Se permite una sesión receptora a la vez. Los intentos se procesan en serie, con 8 s para handshake y 1 s de pausa tras cada intento. Este límite global no equivale a una protección robusta contra denegación de servicio. No exponer el puerto a Internet público en esta etapa.

El código compartido autentica posesión del secreto, no una identidad de usuario o dispositivo persistente. El nombre remoto no es confiable. Usar un canal confiable para compartirlo. El ID local es una etiqueta, no un factor de autenticación.

Se usa SendInput respetando UIPI: no controla la pantalla segura, UAC, aplicaciones de mayor integridad ni Ctrl+Alt+Supr. Nunca se eleva el proceso para sortear estas restricciones. Al salir de la sesión se intentan liberar las teclas y botones inyectados mediante RAII; esto requiere pruebas de fallos adicionales. Un cierre forzado del proceso no ejecuta destructores: no se considera una garantía de recuperación ante todos los fallos.

**No existe bloqueo del teclado/ratón local.** No se invoca BlockInput ni se instalan hooks. Esta función queda pendiente hasta demostrar consentimiento, salida de emergencia independiente, watchdog y recuperación ante pérdida de red/crash. No puede anunciarse como implementada.

Los archivos se restringen a `Received`, rechazan rutas y nombres reservados, verifican SHA-256 y se crean con `create_new`: nunca se sobrescriben. Las lecturas rechazan enlaces simbólicos y rutas cuya carpeta canónica salga del buzón. No hay exploración arbitraria de discos remotos. El usuario local debe evitar colocar enlaces o carpetas redirigidas en el buzón.

El portapapeles requiere permiso propio y una acción manual para enviar/recibir texto (máximo 64 KiB). No se sincroniza silenciosamente.

La base SQLite guarda ID, IP/nombre de equipos, favoritos y algunos eventos. No cifra ese historial local. La auditoría inicial registra aceptación y desconexión normal; no cubre todavía todos los motivos de terminación. Se necesitan retención configurable y exportación/borrado de auditoría antes de una versión estable.

Los binarios no están firmados: no se proporcionó un certificado. No se modifican antivirus ni controles de supervisión. La revisión de licencias y vulnerabilidades transitorias debe completarse antes de publicación general; los lockfiles fijan las versiones descargadas.
