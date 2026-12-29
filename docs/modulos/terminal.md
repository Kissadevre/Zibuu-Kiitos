# Módulo: Terminal

Terminal SSH y local basada en xterm.js en la interfaz y `russh` /
`portable-pty` en Rust.

## Funciones

### Sesiones

- Pestañas, reordenables, con el color del host.
- **Paneles divididos** horizontal y vertical dentro de una pestaña.
- **Broadcast**: escribir una vez y enviar a varias sesiones elegidas; indicador
  visible mientras está activo.
- **Terminal local** con la shell del sistema o la que se indique en Ajustes (bash,
  zsh, fish, PowerShell, cmd…).
- Reconexión: manual con un botón y automática opcional al perder la conexión.
- Keepalive configurable.
- Jump hosts encadenados.
- Agent forwarding opcional por host.

### Port forwarding

- **Local** (`-L`), **remoto** (`-R`) y **dinámico** (`-D`, SOCKS5).
- Ligado a un host, iniciado con la sesión o por separado sin abrir terminal.
- Panel con los túneles activos, tráfico y errores.
- Por defecto se escucha en `127.0.0.1`; escuchar en otra interfaz pide
  confirmación.

### Experiencia

- Temas (incluidos varios conocidos), fuente, tamaño, cursor y scrollback,
  iguales para todas las terminales.
- Búsqueda en el scrollback, enlaces clicables, copiar al seleccionar
  (opcional), pegar con confirmación cuando el texto tiene varias líneas.
- Snippets: insertar un snippet guardado en la sesión actual.
- Renderer WebGL de xterm.js solo en WebView2 (Windows), con respaldo al DOM
  si se pierde el contexto; en WebKit (macOS y Linux) se usa el renderer DOM
  ([multiplataforma](../MULTIPLATAFORMA.md)).

## Flujo de conexión

1. Vue llama `ssh_open(host_id, options)`.
2. Rust resuelve la configuración heredada, credenciales (bóveda o agente) y
   jump hosts.
3. Verifica la host key ([seguridad](../SEGURIDAD.md#host-keys)). Si es nueva
   o cambió, emite un evento y espera la decisión del usuario.
4. Abre el canal `shell` con PTY del tamaño de la terminal.
5. Devuelve `session_id` y transmite la salida por un `Channel`.

## Fuera de alcance

Perfiles de terminal por host, log de sesión a archivo, grabación y reproducción de sesiones, mosh, X11 forwarding, Telnet/serial.
