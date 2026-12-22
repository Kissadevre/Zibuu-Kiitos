# Multiplataforma

## Sistemas soportados

| Sistema | Mínimo | Arquitecturas | Instalador |
|---|---|---|---|
| Windows | Windows 11 | x86_64 | NSIS (`.exe`), instalación por usuario |
| macOS | macOS 13 Ventura | Apple Silicon e Intel (binario universal) | `.dmg` |
| Linux | Ubuntu 24.04 (o equivalente con WebKitGTK 4.1) | x86_64 | `.deb` y AppImage |

ARM64 en Windows y Linux queda pendiente ([PENDIENTES](PENDIENTES.md)).

Pruebas manuales en Ubuntu y macOS. Windows se valida con CI (compilación,
tests y E2E); antes de la 1.0 conviene una prueba manual en una VM.

## Diferencias que afectan al diseño

### WebView

| Sistema | Motor | Nota |
|---|---|---|
| Windows | WebView2 (Chromium) | El más rápido y predecible. Único motor donde la terminal usa el renderer WebGL. |
| macOS | WKWebView (WebKit) | Bueno; revisar atajos con `Cmd`. La terminal usa el renderer DOM de xterm.js: con WebGL el lienzo quedaba en negro (1.0.0). |
| Linux | WebKitGTK 4.1 | El más lento. El renderer WebGL de xterm.js puede fallar con algunos drivers (por ejemplo, NVIDIA con DMA-BUF), así que la terminal usa el renderer DOM. |

### ICMP

| Sistema | Implementación | Requisito |
|---|---|---|
| Linux | Socket ICMP sin privilegios (`SOCK_DGRAM`) | El grupo del usuario dentro de `net.ipv4.ping_group_range`; systemd lo abre para todos por defecto en distros modernas. |
| macOS | Socket ICMP `SOCK_DGRAM` | Ninguno. |
| Windows | API `IcmpSendEcho2` (`iphlpapi`) | Ninguno (los raw sockets exigirían administrador). |

Si el ping no está disponible, el monitor lo informa y sugiere usar TCP.

### Agente SSH

| Sistema | Fuente |
|---|---|
| Linux / macOS | Socket Unix de `SSH_AUTH_SOCK` |
| Windows | Named pipe `\\.\pipe\openssh-ssh-agent` (OpenSSH de Windows) y Pageant |

En macOS, una app abierta desde el Dock puede no heredar `SSH_AUTH_SOCK` de la
shell: se intenta leerla de `launchctl` y se permite fijar la ruta en Ajustes.

### Keyring

Keychain (macOS), Credential Manager (Windows) y Secret Service (Linux, vía
GNOME Keyring o KWallet). Si Secret Service no existe, "recordar en este
equipo" se oculta.

### Terminal local

`portable-pty`: PTY Unix en Linux/macOS y ConPTY en Windows. Shell por defecto:
`$SHELL` (Linux/macOS) y PowerShell (Windows).

### Bandeja del sistema

En GNOME, el icono de bandeja necesita la extensión AppIndicator (Ubuntu la
trae activada). Si no hay bandeja disponible, cerrar la ventana minimiza en
lugar de ocultar.

### Rutas

Directorios de datos, configuración y logs por plataforma con `directories`
(identificador `net.zibuu.kiitos`). Ver [arquitectura](ARQUITECTURA.md#persistencia).

## Instalación sin firma

Al principio los instaladores no se firman ([ADR 0005](adr/0005-proyecto-publico.md)):

- **macOS**: Gatekeeper bloquea la primera apertura. Hay que ir a Ajustes del
  sistema → Privacidad y seguridad → "Abrir igualmente".
- **Windows**: SmartScreen avisa. "Más información" → "Ejecutar de todas
  formas".
- **Linux**: sin advertencias. AppImage necesita FUSE 2 (`libfuse2t64` en
  Ubuntu 24.04).

El README debe explicar estos pasos.
