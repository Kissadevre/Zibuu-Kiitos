# Guía de uso

Esta guía explica cómo instalar Kiitos y usar cada módulo. El diseño técnico
está en el resto de [docs/](README.md).

> **Estado:** todos los módulos están disponibles en las betas previas a la
> 1.0. Los avisos y límites conocidos están en [PENDIENTES](PENDIENTES.md).

## Instalación

Descarga el instalador de la última versión en
[Releases](https://github.com/Kissadevre/Zibuu-Kiitos/releases):

| Sistema | Archivo | Notas |
|---|---|---|
| Windows 11 | `Kiitos_<versión>_x64-setup.exe` | Se instala para tu usuario, sin permisos de administrador. SmartScreen puede advertir: «Más información» → «Ejecutar de todas formas». |
| macOS 13+ | `Kiitos_<versión>_universal.dmg` | Arrastra Kiitos a Aplicaciones. La primera vez, Gatekeeper la bloquea: Ajustes del sistema → Privacidad y seguridad → «Abrir igualmente». |
| Ubuntu 24.04+ | `kiitos_<versión>_amd64.deb` o `.AppImage` | `sudo apt install ./kiitos_<versión>_amd64.deb`. La AppImage necesita `libfuse2t64`. |

Los instaladores todavía no están firmados ([ADR 0005](adr/0005-proyecto-publico.md)).
Las actualizaciones sí: Kiitos solo instala versiones firmadas con su llave.

## Primer arranque

1. **Contraseña maestra.** Protege tus llaves, contraseñas y tokens. Usa al
   menos 8 caracteres; mejor una frase larga. **No se puede recuperar**: si la
   olvidas, pierdes los secretos (los hosts y grupos se conservan).
2. **Recordar en este equipo** (opcional): guarda la llave de la bóveda en el
   llavero del sistema para no escribir la contraseña cada vez. Cualquiera con
   tu sesión del sistema podrá abrir Kiitos.
3. **Importar**: puedes traer tus hosts de `~/.ssh/config` y tus llaves de
   host conocidas de `~/.ssh/known_hosts`.

La bóveda se bloquea sola tras 15 minutos sin actividad (Ajustes →
Seguridad). Bloqueada, Kiitos oculta todo hasta que la desbloquees; las
sesiones abiertas y el monitoreo siguen funcionando.

## Hosts

- **Grupos** anidados con valores por defecto (puerto, usuario, identidad)
  que heredan sus hosts. **Tags** libres para filtrar y para elegir destinos.
- **Autenticación**: contraseña, llave de la bóveda, agente SSH del sistema,
  identidad (usuario + credencial reutilizable) o preguntar al conectar.
- **Jump host**: conecta a través de otro host (se pueden encadenar).
- **Probar conexión** abre una conexión, ejecuta `uname -sr` y la cierra.
- La primera vez que te conectas a un servidor, Kiitos muestra la huella
  SHA-256 de su llave. Compruébala y elige «Confiar siempre». Si la llave
  cambia después, la conexión se bloquea con un aviso: puede ser un
  reinstalado legítimo o un ataque.

## Terminal

- Pestañas y **paneles divididos** (cada panel puede ser otro host).
- **Broadcast**: elige paneles y lo que escribas se envía a todos (borde
  violeta mientras está activo).
- **Terminal local** con tu shell (bash, zsh, PowerShell…).
- Buscar en el historial con `Ctrl+Shift+F`; pegar varias líneas pide
  confirmación.
- **Túneles** (port forwarding) por host: local (`-L`), remoto (`-R`) y
  dinámico SOCKS5 (`-D`). Los marcados como automáticos se abren con la
  primera terminal del host.

## Llaves SSH

Genera (Ed25519, RSA 3072/4096, ECDSA P-256/P-384), importa (OpenSSH, PEM,
PuTTY), exporta y **despliega** llaves en un host (añade la pública a
`~/.ssh/authorized_keys` sin duplicarla). También puedes usar las llaves de tu
agente SSH (OpenSSH agent, Pageant, 1Password, Bitwarden, KeePassXC) sin que
Kiitos las vea.

## SFTP

Dos paneles: este equipo y un host, o dos hosts. Arrastra para copiar; la cola
muestra progreso, velocidad y permite pausar, cancelar y reanudar. Entre dos
hosts, los datos pasan por tu equipo. Cuando un archivo ya existe puedes
sobrescribir, omitir, renombrar, sobrescribir si es más nuevo o reanudar.

## Editar archivos

En SFTP, «Editar» (o doble clic en un archivo de texto) abre el archivo en una
pestaña. Al guardar, Kiitos avisa si alguien lo cambió mientras tanto, deja
una copia `.bak` y, para archivos de root, usa sudo con la contraseña que le
des (puedes recordarla en la bóveda). Tras guardar puede validar nginx, sshd o
Compose. Todo lo que cambia un servidor queda en Ajustes → Registro de
acciones. Detalles en [editor](modulos/editor.md).

## Docker

El módulo Docker muestra los contenedores de un host agrupados por proyecto de
Compose, con su CPU y RAM. Desde ahí puedes iniciar, detener o reiniciar un
contenedor o un proyecto completo, actualizar un proyecto (`pull` + `up -d`),
ver sus logs en vivo y abrir una shell dentro. Kiitos nunca borra
contenedores, volúmenes ni imágenes. Detalles en [docker](modulos/docker.md).

## Sistema

El módulo Sistema lista los servicios de systemd de un host (también los
deshabilitados), con su estado y acciones para iniciarlos, detenerlos,
reiniciarlos, recargarlos, habilitarlos o deshabilitarlos. Los servicios de
los que depende el acceso al servidor (SSH, VPN, red, Docker) piden escribir
su nombre para confirmar. La pestaña Logs sigue en vivo el journal, archivos
(con favoritos por host) o contenedores. Detalles en [sistema](modulos/sistema.md).

## Minecraft

El módulo Minecraft abre una consola RCON para tus servidores Paper. Lo
recomendado es el túnel SSH, que llega al RCON por el host sin abrir el
puerto a la red. La consola muestra los colores de Minecraft, recuerda tus
comandos, autocompleta también los de tus plugins, enseña jugadores y TPS, y
sigue `latest.log` en vivo. La contraseña RCON se guarda en la bóveda.
Detalles en [minecraft](modulos/minecraft.md).

## Escritorios

El módulo Escritorios muestra y controla escritorios remotos por VNC. Lo
recomendado es el túnel SSH: el puerto VNC no se abre a la red y el tráfico
va cifrado. En la vista de un escritorio tienes teclas especiales como
Ctrl+Alt+Supr, portapapeles compartido y capturas. Los mosaicos muestran
varios escritorios en vivo a la vez; un clic abre uno en grande para
controlarlo. Detalles en [escritorios](modulos/escritorios.md).

## Monitoreo

Checks de ping, TCP, HTTP(S), DNS, certificados TLS, comandos SSH, UDP, SNMP
v2c y bases de datos (MariaDB/MySQL, PostgreSQL, Redis).

- **Solo funciona con Kiitos abierto** (también minimizado en la bandeja).
  Cuando está cerrado o el equipo duerme, el historial muestra «sin datos» en
  gris, nunca una caída. El uptime se calcula sobre el tiempo observado y la
  **cobertura** indica cuánto del periodo se observó.
- **Reintentos** antes de declarar una caída e **intervalo** de cada check.
- **Alertas** al cambiar de estado: notificación del sistema, webhook o
  Telegram. **Mantenimiento** silencia un monitor durante un tiempo.
- El historial detallado se guarda 30 días y los resúmenes por hora, 1 año.

## Zabbix

Agrega uno o varios servidores Zabbix 7.0+ con un **token de API**
(Zabbix → Usuarios → Tokens de API). Recomendado: un usuario de solo lectura,
con permiso de reconocimiento si quieres reconocer problemas desde Kiitos.
Verás los problemas de todos los servidores, podrás reconocerlos y consultar
métricas y gráficas. «Vincular automáticamente» enlaza tus hosts de Kiitos con
los de Zabbix por dirección o nombre.

## Automatizaciones

- **Snippets**: comandos con variables `{{nombre}}` para insertar en una
  terminal.
- **Automatizaciones**: pasos (comando, script, subir, descargar, esperar,
  condición) sobre hosts, grupos o tags, con concurrencia y «detener al
  primer error». **Simular** muestra los destinos y los comandos sin ejecutar.
- **Programación** con cron (`0 2 * * *` = todos los días a las 02:00). Solo
  se ejecuta con Kiitos abierto y la bóveda desbloqueada; las ejecuciones
  perdidas se registran y, si lo eliges, se ejecutan una vez al abrir.

## Importar y exportar

Ajustes → Importar/Exportar. El archivo JSON **nunca** incluye contraseñas,
llaves privadas ni tokens. También importa `~/.ssh/config` y CSV
(`name,address,port,username,group,tags`).

## Respaldo

Ajustes → Respaldo crea un archivo `.kiitosbak` con **todo**, incluidas
llaves, contraseñas y tokens, cifrado con una contraseña propia (mínimo 12
caracteres). Guárdalo fuera del equipo; si olvidas su contraseña, no se puede
abrir.

Para restaurarlo, elige el archivo en Ajustes → Respaldo, o en la primera
pantalla de un equipo nuevo:

- **Reemplazar** deja todo como estaba en el respaldo. Antes guarda una copia
  de lo actual y después reinicia Kiitos.
- **Combinar** agrega solo lo que falta.

Detalles en [respaldo](modulos/respaldo.md).

## Actualizaciones

Ajustes → General: canal **estable** (recomendado) o **beta**. Kiitos
comprueba al iniciar y te pregunta antes de instalar.

## Datos y diagnóstico

| Sistema | Carpeta de datos |
|---|---|
| Linux | `~/.local/share/kiitos` |
| macOS | `~/Library/Application Support/net.zibuu.kiitos` |
| Windows | `%APPDATA%\zibuu\kiitos\data` |

Ajustes → Acerca de → «Copiar diagnóstico» copia la versión, el sistema y los
últimos registros (sin secretos). Para reportar un problema de seguridad, sigue
[SECURITY.md](../SECURITY.md).
