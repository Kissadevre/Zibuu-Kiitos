# Escritorios: VNC y mosaico

Módulo de la barra lateral para ver y controlar escritorios remotos por VNC,
uno a uno o varios a la vez en mosaicos. Plan en
[PLAN-1.1 §6](../PLAN-1.1.md#6-escritorios-remotos-vnc-y-mosaico) y
decisión técnica en [ADR 0011](../adr/0011-vnc.md).

## Escritorios

Tabla `vnc_desktop` (migración `0005_vnc.sql`):

- **Datos:** nombre, host asociado, modo, dirección y puerto VNC (por
  defecto `127.0.0.1:5900`; la pantalla `:N` suele ser el puerto `5900+N`),
  y calidad y compresión de la vista grande (0–9).
- **Contraseña VNC:**
  - Opcional. Se guarda cifrada en la bóveda (`password_secret_id`).
  - Al editar, dejarla vacía conserva la actual y «Quitar contraseña» la
    borra. Una contraseña nueva solo reemplaza a la anterior si el
    escritorio se guardó.
  - Máximo de 8 bytes (las letras con acento o la «ñ» cuentan doble): es el
    límite de la autenticación VNC clásica. Kiitos rechaza las más largas en
    lugar de recortarlas en silencio.
- **Modos:**
  - **Túnel SSH** (recomendado): un canal `direct-tcpip` de la conexión SSH
    del host hacia la dirección VNC. El puerto VNC no se expone a la red y
    el tráfico va cifrado por SSH.
  - **Directo:** TCP a la dirección y el puerto. VNC clásico no cifra, así
    que solo se recomienda dentro de la VPN.
- **Respaldo:** escritorios y mosaicos entran en el respaldo.
- **Borrado:** si se borra el host, se borran sus escritorios y sus
  contraseñas, y salen de los mosaicos.

## Cómo se conecta

- Rust abre la conexión, negocia RFB 3.3, 3.7 o 3.8 y se autentica, sin
  contraseña o con la contraseña VNC clásica (DES con reto).
- Después presenta a noVNC, en la interfaz, un servidor sin autenticación y
  pasa los bytes por IPC. No se abre ningún puerto local y la contraseña
  nunca llega a la interfaz.
- Todas las sesiones son compartidas: el mosaico y la vista grande del mismo
  escritorio conviven sin desconectarse.
- **Control de flujo** en ambos sentidos:
  - Hacia el servidor, una cola acotada que frena los envíos. Si se
    acumulan más de 4 MiB, la sesión se cierra.
  - Hacia la interfaz, la interfaz confirma lo que consume (`vnc_ack`) y
    Rust deja de leer del servidor con más de 8 MiB sin confirmar.
- Escribir en un escritorio cuenta como actividad para el bloqueo
  automático; las vistas de solo lectura del mosaico no.
- Hasta 32 sesiones a la vez. Al bloquear la bóveda o recargar la interfaz
  se cierran todas.

## Vista de un escritorio

- Teclado y ratón, ajustada a la ventana.
- **Teclas especiales:** Ctrl+Alt+Supr, Ctrl+Alt+F1…F12, Super, Alt+Tab,
  Esc e Imprimir pantalla.
- **Portapapeles** de texto en ambos sentidos.
- **Captura de pantalla:** PNG, guardada donde elijas con el diálogo del
  sistema.

## Mosaicos

Tablas `vnc_mosaic` y `vnc_mosaic_item`:

- Nombre, escritorios en orden (hasta 16), columnas (automático o 1–8), y
  calidad y compresión de los mosaicos (por defecto 2 y 9, para ahorrar red
  y CPU).
- Cada mosaico muestra su escritorio en vivo y sin control, con su estado y
  un botón para reintentar.
- Un clic abre la vista grande con control. «Controlar aquí» activa el
  control dentro del mosaico, con un borde que indica adónde van las teclas.
- Las conexiones se abren escalonadas y se cierran al salir de la vista.

## Errores

| Código | Significado |
|---|---|
| `vnc_auth` | Contraseña VNC incorrecta |
| `vnc_password_required` | El servidor pide contraseña y el escritorio no tiene una |
| `vnc_unsupported_auth` | El servidor solo ofrece tipos no admitidos aún (VeNCrypt, Apple Remote Desktop…): activa la contraseña VNC clásica, o ninguna detrás del túnel SSH |
| `vnc_timeout`, `vnc_io` | El servidor VNC no responde: revisa que esté en marcha, la dirección y el puerto |
| `vnc_refused` | El servidor rechazó la conexión (se muestra su motivo) |
| `vnc_protocol` | Respuesta inesperada: probablemente no es un servidor VNC |
| `vnc_too_many` | Más de 32 escritorios abiertos a la vez |
