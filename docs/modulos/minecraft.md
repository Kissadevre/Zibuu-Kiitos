# Minecraft: consola RCON

Módulo de la barra lateral para administrar servidores Paper por RCON. Plan
en [PLAN-1.1 §5](../PLAN-1.1.md#5-consola-de-minecraft-rcon).

## Servidores

Tabla `minecraft_server` (migración `0004_minecraft.sql`):

- **Datos:** nombre, host asociado, modo, dirección y puerto de RCON
  (por defecto `127.0.0.1:25575`), carpeta del servidor y ruta del log
  (vacía: `<carpeta>/logs/latest.log`). «Leer con sudo» aplica al log.
- **Contraseña RCON:** se guarda cifrada en la bóveda
  (`password_secret_id`); al editar, dejarla vacía conserva la actual. Una
  contraseña nueva solo reemplaza a la anterior si el servidor se guardó.
- **Modos:**
  - **Túnel SSH** (recomendado): un canal `direct-tcpip` de la conexión SSH
    del host hacia la dirección de RCON. El puerto RCON nunca se expone a la
    red.
  - **Directo:** TCP a la dirección y el puerto, por ejemplo por la VPN.
- **Respaldo:** los servidores entran en el respaldo; el historial no.
- **Borrado:** si se borra el host, se borran sus servidores y sus
  contraseñas RCON.

## Protocolo

El crate `kiitos-rcon` implementa Source RCON sobre cualquier flujo
asíncrono:

- Paquetes de autenticación (3) y de comando (2).
- Una autenticación fallida responde con id -1 (`rcon_auth`).
- Las respuestas de más de 4096 bytes llegan en varios paquetes con el mismo
  id. Tras un fragmento completo, Kiitos envía un paquete marcador de tipo
  desconocido: el servidor lo contesta después de todos los fragmentos, y ahí
  termina la respuesta. Una respuesta completa tiene un máximo de 1 MiB.
- Los comandos tienen un máximo de 1446 bytes (`rcon_too_long`).
- El límite de espera es de 10 s por operación completa (escrituras y
  todos los fragmentos; `rcon_timeout`).

Cada acción abre una sesión: conecta, se autentica, ejecuta y cierra.

## Consola

- **Respuestas:** se muestran con los colores de Minecraft (códigos `§`).
- **Historial:** comandos por servidor (500 como máximo,
  `minecraft_history`). No guarda los que contienen `password`, `pass`,
  `token`, `secret`, `key`, `login`, `register` o `auth`.
- **Autocompletado:** comandos de vanilla y Paper, más los que lista `help`
  en el servidor (incluidos los de plugins), guardados en
  `minecraft_server.completions` y actualizables a pedido.
- **Jugadores y rendimiento:** `list`, `tps` y `mspt` (estos dos de Paper),
  cada 10 s mientras la consola está abierta. Esta lectura automática no se
  registra.
- **Log:** `latest.log` en vivo junto a la consola, con el visor de logs (por
  SSH, con sudo si se configuró).
- **Registro de acciones:** cada comando enviado deja solo su nombre (la
  primera palabra) y el resultado, nunca los argumentos.

## Errores

| Código | Significado |
|---|---|
| `rcon_password_required` | El servidor no tiene contraseña RCON guardada |
| `rcon_auth` | Contraseña RCON incorrecta |
| `rcon_timeout`, `rcon_io` | RCON no responde: revisa `enable-rcon` y `rcon.port` en `server.properties` y la dirección |
| `rcon_protocol` | Respuesta inesperada del servidor |
