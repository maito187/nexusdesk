# Uso de la versión inicial LAN

1. Ejecuta NexusDesk en ambos equipos Windows con WebView2 instalado.
2. En el receptor, pulsa **Iniciar receptor**. Si Windows solicita acceso de red, el usuario debe decidir si autoriza la red privada correspondiente. No abras este puerto a Internet público.
3. Obtén la IP LAN del receptor desde la configuración de red de Windows. El puerto es TCP 47990 y ambos equipos deben tener una ruta de red entre sí. También se admite una IP Tailscale previamente configurada.
4. Comparte la IP y el código de un solo uso por un canal de confianza. El ID de nueve cifras no conecta en esta versión.
5. En el operador, introduce IP y código y pulsa **Conectar**.
6. El receptor verifica quién solicita acceso, marca los permisos y pulsa **Autorizar sesión**. Rechazar o dejar caducar no concede acceso.
7. En el visor, haz clic sobre la imagen para dirigir el teclado al escritorio remoto. Escape pausa la entrada; el botón Entrada activa/pausada permite recuperarla. El teclado y ratón locales del receptor nunca se bloquean.
8. Usa **Archivos** para enviar un archivo local o descargar desde el buzón remoto. Máximo 1 MiB; un nombre existente provoca un error y no se sobrescribe. Usa los botones de texto para intercambiar portapapeles si existe permiso.
9. Pulsa **Desconectar** en el operador o **Finalizar y recuperar control** en el receptor. Cerrar el receptor también termina el proceso; el receptor nunca sigue ejecutándose oculto.

El ejecutable normal usa `%LOCALAPPDATA%/org.nexusdesk.desktop` para los datos y `Received` para los archivos. La distribución portable contiene `nexusdesk-portable.flag`: al estar presente junto al EXE, guarda SQLite y Received en una carpeta `data` junto al ejecutable. Extrae el ZIP en una carpeta con permiso de escritura. Ambos modos necesitan el runtime WebView2 de Windows.

Errores habituales: IP incorrecta, firewall, receptor detenido, código ya consumido/cambiado, rechazo o expiración del consentimiento. UAC y aplicaciones elevadas no se controlan mediante SendInput desde este proceso.
