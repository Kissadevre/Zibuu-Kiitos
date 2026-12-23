# Plan de la versión 1.1

Cinco funciones nuevas decididas el 2026-12-22. Cada una sale como beta
propia (`1.1.0-beta.N`) en cuanto está lista; la estable 1.1.0 sale cuando las
cinco están probadas y el dueño da el visto bueno.

| Orden | Función | Beta | Módulo |
|---|---|---|---|
| 1 | [Respaldo cifrado de la bóveda](#1-respaldo-cifrado-de-la-bóveda) | 1.1.0-beta.1 | Ajustes |
| 2 | [Editor de archivos remotos](#2-editor-de-archivos-remotos) | 1.1.0-beta.2 | SFTP |
| 3 | [Panel de Docker](#3-panel-de-docker) | 1.1.0-beta.3 | Docker (nuevo) |
| 4 | [Servicios y logs](#4-servicios-y-logs) | 1.1.0-beta.4 | Sistema (nuevo) |
| 5 | [Consola de Minecraft (RCON)](#5-consola-de-minecraft-rcon) | 1.1.0-beta.5 | Minecraft (nuevo) |

Antes de empezar, las bases compartidas (sudo, registro de acciones y flujo de
logs) se construyen una sola vez: ver [bases comunes](#bases-comunes).

Decisiones de arquitectura: [ADR 0009](adr/0009-respaldo-cifrado.md) (respaldo
con secretos) y [ADR 0010](adr/0010-acciones-en-servidores.md) (sudo,
confirmaciones y auditoría).

## Bases comunes

### sudo con contraseña en la bóveda

- Antes de una acción que lo necesita, Kiitos prueba `sudo -n true`. Si el
  servidor tiene `NOPASSWD`, no pide nada.
- Si hace falta contraseña, la pide una vez por host. Con «Recordar en la
  bóveda» queda cifrada como secreto del host; sin esa opción vive en memoria
  hasta que la bóveda se bloquea.
- Se envía por stdin con `sudo -S -p '' -- <comando>`, nunca por la terminal
  interactiva, en argumentos ni en logs.
- Si la contraseña es incorrecta, se descarta y se vuelve a pedir.

### Registro de acciones (auditoría local)

- Toda acción que cambia algo en un servidor queda registrada: reiniciar un
  contenedor o servicio, `compose pull/up`, `enable/disable`, guardar un
  archivo y comandos RCON.
- Cada entrada guarda fecha, host, módulo, acción, objetivo, resultado y
  detalle del error. Nunca guarda contraseñas ni el contenido de archivos.
- Se consulta en Ajustes → Registro de acciones, con filtros por host,
  módulo y resultado. Retención: 90 días o 10 000 entradas.
- Es local: no se exporta ni entra en el respaldo.

### Flujo de logs

Un mismo componente sirve para los logs de Docker, journalctl, archivos y
`latest.log`:

- Seguimiento en vivo por un canal binario, como la terminal.
- Búfer de 10 000 líneas, pausa, búsqueda, resaltado por nivel (error, warn,
  info) y exportación a archivo.

## 1. Respaldo cifrado de la bóveda

**Qué resuelve:** Kiitos no sincroniza y la exportación no lleva secretos.
Si se pierde el equipo, hoy se pierden las llaves y contraseñas.

**Cómo funciona:**

- En Ajustes → Respaldo, el botón «Crear respaldo» pide una **contraseña
  propia del respaldo**, distinta de la maestra. Mínimo 12 caracteres, con
  confirmación e indicador de fortaleza. El respaldo es **solo manual**.
- Genera un archivo `.kiitosbak` con todo: hosts, grupos, identidades, llaves
  privadas, contraseñas, known_hosts, túneles, monitores y canales, snippets,
  automatizaciones, servidores Zabbix, favoritos SFTP y ajustes.
- Quedan fuera el historial de monitoreo, el historial de ejecuciones, el
  registro de acciones y los ajustes propios del equipo (ventana, llavero).
- **Formato:** cabecera JSON en claro (versión, parámetros Argon2id, sal,
  nonce) y cuerpo cifrado con XChaCha20-Poly1305 (clave derivada con
  Argon2id). La cabecera va como AAD, así que cualquier cambio se detecta.

**Restaurar:**

- Se puede restaurar desde la pantalla inicial, sin bóveda, o desde Ajustes
  con una bóveda existente.
- Con una bóveda existente se elige entre dos modos:
  - **Reemplazar:** deja la bóveda igual que en el respaldo. Antes copia la
    base actual, cifrada con la maestra actual, a
    `backups/antes-de-restaurar-<fecha>.db`.
  - **Combinar:** agrega lo que falta y no toca lo existente. Muestra una
    vista previa de cambios (reutiliza la lógica de importación).
- Al restaurar, los secretos se vuelven a cifrar con la clave de la bóveda de
  destino.

**Pruebas:**

- Ida y vuelta completa del respaldo.
- Contraseña incorrecta.
- Archivo alterado (falla la AAD).
- Reemplazar y combinar sobre una bóveda con datos.
- Prueba en la app empaquetada real.

## 2. Editor de archivos remotos

**Qué resuelve:** editar un `nginx.conf`, un `.env` o un `paper-global.yml`
sin descargar el archivo ni usar `nano`.

**Cómo funciona:**

- Desde SFTP, «Editar», o doble clic en un archivo de texto, abre una pestaña
  de editor con **CodeMirror 6**, cargado bajo demanda.
- **Resaltado:** nginx, YAML, JSON, shell, PHP, `.env`, properties,
  Java/Kotlin, SQL, Dockerfile, INI/TOML, XML y Markdown.
- **Funciones:** búsqueda y reemplazo, ir a línea, plegado y ajuste de línea.
- **Tamaño:** sin límite, pero a partir de 5 MB avisa antes de abrir. Si el
  archivo parece binario (bytes NUL), lo rechaza.
- **Formato del archivo:** se conservan la codificación UTF-8, los finales de
  línea (LF o CRLF) y el salto final. Un archivo que no es UTF-8 se abre solo
  lectura, con aviso.

**Al guardar:**

1. **Cambios externos:**
   - Se comparan tamaño, fecha y hash con los del momento de abrir.
   - Si el archivo cambió en el servidor, se muestra un diff (vista de
     fusión de CodeMirror) con tres opciones: sobrescribir, recargar o
     cancelar.
2. **Copia `.bak`:**
   - Antes de escribir se copia el original a `<archivo>.bak`, junto a él.
   - Se puede desactivar en Ajustes.
   - La escritura usa el reemplazo seguro de SFTP (archivo temporal y
     rename) y conserva permisos y dueño.
3. **Guardar con sudo:**
   - Si no hay permiso, ofrece «Guardar con sudo».
   - Sube a un temporal propio (0600) y ejecuta
     `sudo install -m <modo> -o <dueño> -g <grupo>` sobre el destino.
   - Para leer archivos de root se usa `sudo cat`.
4. **Validación opcional después de guardar:**
   - Configuración de nginx: `nginx -t`.
   - `sshd_config`: `sshd -t`.
   - Archivos de Docker Compose: `docker compose config -q`.
   - YAML y JSON se validan localmente antes de subir.
   - Si la validación falla, avisa y ofrece restaurar el `.bak`.

**Registro de acciones:** guardado (archivo, host, resultado), sin contenido.

## 3. Panel de Docker

**Módulo nuevo en la barra lateral, con selector de host.** Usa el `docker`
del servidor por SSH, sin agentes.

**Qué incluye:**

- **Contenedores y proyectos Compose:**
  - Lista agrupada por proyecto (etiquetas `com.docker.compose.*`), con
    estado, imagen, puertos y salud.
  - CPU y RAM de `docker stats --no-stream`, cada 5 s mientras la vista está
    visible.
- **Logs en vivo:** `docker logs -f --tail 500 --timestamps`, con el
  [flujo de logs](#flujo-de-logs).
- **Start, stop y restart**, de un contenedor o de un proyecto completo, con
  confirmación.
- **Shell en el contenedor:** pestaña de terminal con
  `docker exec -it <id> bash`, que usa `sh` si no hay `bash`.
- **Compose pull + up -d:**
  - Se ejecuta en el directorio del proyecto (etiqueta `working_dir`).
  - Muestra la salida en vivo y pide confirmación antes de empezar.

**Fuera de alcance, siempre:**

- `down -v`, `system prune` y borrar volúmenes, imágenes o redes.
- Editar el `compose.yaml` desde este panel: se hace con el editor.

**Permisos:** si `docker ps` responde «permission denied», usa sudo.

**Registro de acciones:** start, stop, restart y pull/up.

## 4. Servicios y logs

**Módulo nuevo «Sistema»** en la barra lateral, con selector de host y dos
pestañas: Servicios y Logs.

**Servicios (systemd):**

- **Lista de unidades:** activas, caídas y deshabilitadas, con filtro y
  detalle (`systemctl status`).
  - Fuente: `systemctl list-unit-files --type=service` (todas las instaladas,
    incluidas las deshabilitadas que no están cargadas) combinado con
    `systemctl list-units --type=service --all` (estado en ejecución), ambos
    con `--output=json`.
  - Si systemd es antiguo, se lee el formato `--plain --no-legend`.
- **Acciones:** start, stop, restart y reload, más enable y disable.
- **Unidades críticas:** sshd/ssh, OpenVPN, WireGuard, networking,
  NetworkManager, systemd-networkd y docker. Para detenerlas, reiniciarlas o
  deshabilitarlas hay que escribir el nombre de la unidad: un error puede
  cortar el acceso al servidor.
- Un botón abre directamente los logs del servicio.

**Logs:**

- **journalctl:**
  - Del sistema o por unidad, con `journalctl -f -o json`.
  - Filtros por prioridad y por texto.
- **Archivos:**
  - `tail -n 500 -F <ruta>`, por ejemplo `/var/log/nginx/error.log` o los
    logs de aaPanel.
  - Usa sudo si no hay permiso de lectura.
  - Las rutas se pueden guardar como favoritas por host.
- **Docker:** los logs de un contenedor también aparecen como fuente.
- **Vista unificada:** varias fuentes en paneles, con el mismo búfer,
  búsqueda y resaltado.

**Integración con Monitoreo:** cuando un check cae, «Ver logs» abre el
servicio o archivo asociado al monitor, si tiene uno configurado.

**Registro de acciones:** start, stop, restart, reload, enable y disable.

## 5. Consola de Minecraft (RCON)

**Módulo nuevo «Minecraft»** con la lista de servidores Paper.

**Servidor:**

- **Datos:** nombre, host asociado, directorio del servidor, puerto y
  contraseña de RCON. La contraseña se guarda en la bóveda.
- **Conexión**, elegible por servidor:
  - **Por túnel SSH** al host, hacia `127.0.0.1:<puerto>`. Es la opción por
    defecto: el RCON nunca se expone a la red.
  - **Directa** a `IP:puerto`, por ejemplo por la VPN.
- **Protocolo RCON** propio en Rust (paquetes Source RCON: autenticación y
  comandos), con soporte para respuestas largas en varios paquetes.

**Consola:**

- **Comandos:**
  - Las respuestas muestran los colores de Minecraft (códigos `§`).
  - **Historial** de comandos por servidor (500 entradas).
  - **Autocompletado:** comandos de vanilla y Paper, más los de tus plugins,
    leídos de `help` y guardados por servidor.
- **`latest.log` en vivo**, por SSH (`<directorio>/logs/latest.log`), junto a
  la consola. RCON solo devuelve la respuesta de cada comando, no el chat ni
  los eventos.
- **Jugadores y rendimiento:**
  - Panel con jugadores conectados (`list`) y TPS/MSPT (`tps`, `mspt` de
    Paper).
  - Se actualiza cada 10 s, solo mientras la consola está abierta.

**Registro de acciones:** cada comando enviado, con solo su nombre (la primera
palabra, por ejemplo `op` o `whitelist`) y el resultado. Los argumentos no se
registran porque los comandos de plugins pueden llevar contraseñas o tokens.
Los comandos de lectura del panel automático no se registran.

**Historial:** guarda el comando completo para repetirlo, excepto los que
parecen llevar credenciales: comandos que contienen `password`, `pass`,
`token`, `secret`, `key`, `login`, `register` o `auth`. Esos no se guardan,
y el historial se borra al bloquear la bóveda si así se configura.

## 6. Escritorios remotos (VNC) y mosaico

Añadido después de las cinco primeras betas (dueño, 2026-12-23). Se publica
como **1.1.0-beta.6**, dentro de la 1.1: la estable espera también a VNC.

**Módulo nuevo «Escritorios»** con su propia lista. Cada escritorio puede
usar un host para el túnel, y un host puede tener varios (pantallas `:0`,
`:1`…).

**Escritorio:**

- **Datos:** nombre, host asociado, dirección y puerto VNC (por defecto
  `127.0.0.1:5900`), contraseña VNC en la bóveda (opcional) y calidad y
  compresión de la vista grande.
- **Conexión**, por escritorio:
  - **Túnel SSH** por el host hacia la dirección VNC (recomendado: el puerto
    no se abre a la red).
  - **Directa**, por ejemplo por la VPN.
- **Autenticación:** contraseña VNC clásica o sin contraseña.

**Motor:**

- noVNC (MPL-2.0) en la interfaz dibuja el escritorio y maneja el teclado,
  el ratón y el portapapeles.
- El backend en Rust abre la conexión, hace la negociación y la
  autenticación VNC, y luego pasa los bytes a noVNC por IPC.
- La contraseña nunca llega a la interfaz, y Kiitos no abre ningún puerto
  local. Detalles en [ADR 0011](adr/0011-vnc.md).

**Vista de un escritorio:**

- Teclado y ratón, ajustada a la ventana.
- **Teclas especiales:** Ctrl+Alt+Supr, Ctrl+Alt+F1…F12, Super, Alt+Tab y
  Esc, que el sistema local suele interceptar.
- **Portapapeles compartido** de texto en ambos sentidos.
- **Captura de pantalla** a PNG.

**Mosaico:**

- **Mosaicos guardados con nombre** (por ejemplo «Oficina»), con sus
  escritorios y su orden. La cuadrícula se ajusta sola o con columnas fijas.
  Entran en el respaldo.
- **Vistas en vivo** de solo lectura, a calidad baja y compresión alta,
  ajustables por mosaico.
- **Clic** en un mosaico: abre la vista grande con control. También se puede
  activar el control dentro del mosaico.
- **Estado por mosaico:** conectando, conectado, error con motivo y
  reintento.
- Las conexiones del mosaico se cierran al salir de la vista y al bloquear
  la bóveda.

**Sesiones:** todas compartidas (`shared`), para que la vista grande y el
mosaico del mismo escritorio convivan sin desconectar a nadie.

## Interfaz

- La barra lateral suma cuatro módulos: **Docker**, **Sistema** (Servicios y
  Logs), **Minecraft** y **Escritorios**. Cada uno tiene un selector de host o servidor.
- Las pestañas nuevas (editor, logs de contenedor, consola RCON) usan el
  mismo sistema de pestañas que la terminal.
- Antes de cada beta, Codex hace el mockup y la interfaz siguiendo
  [UI](UI.md).

## Pruebas de cada beta

- **Rust:**
  - Pruebas unitarias.
  - Integración en Docker (`tests/docker`):
    - Un host SSH con Docker y systemd para el panel y los servicios.
    - Un servidor RCON de prueba.
  - Un Paper real para RCON, si es viable en CI; si no, se prueba localmente
    en Paimon.
- **Frontend:** Vitest y Playwright con el mock.
- **App empaquetada real:** sonda en Xvfb
  ([pruebas de la app empaquetada](CALIDAD.md)), que la 1.0.0 demostró
  necesaria.
- **Prueba manual del dueño** en macOS y Ubuntu.

## Pendientes de decidir más adelante

- Publicar la 1.0.1 estable antes de la primera beta de 1.1. Recomendado: sí,
  para que el canal estable tenga el arreglo de la terminal.
