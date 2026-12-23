# Acciones en servidores: sudo, registro y logs

Bases comunes del editor, Docker, Sistema y Minecraft
([ADR 0010](../adr/0010-acciones-en-servidores.md)).

## sudo

- **Sin contraseña:** antes de una acción con sudo, Kiitos prueba `sudo -n`.
  Si el host tiene `NOPASSWD`, no pide nada.
- **Con contraseña:**
  - La pide una vez por host y la comprueba en el servidor.
  - Vive en memoria hasta que la bóveda se bloquea. Con «Recordar en la
    bóveda» también se guarda cifrada (`host.sudo_secret_id`).
  - Queda ligada al destino `usuario@dirección:puerto`, con toda la ruta de
    jump hosts. Si el host pasa a
    apuntar a otro servidor o usuario (también por un cambio de grupo o
    identidad), no se envía: se olvida y se pide de nuevo.
- **Envío:** la contraseña viaja solo por stdin con `sudo -k -S -p '' -- sh -c
  '<comando>'`. Con `-k`, sudo la lee en cada llamada aunque haya una sesión
  de sudo abierta. Además, el comando corre con su entrada en `/dev/null`, así
  que la contraseña nunca le llega aunque una regla NOPASSWD haga que sudo no
  la lea. Con
  `LC_ALL=C`, sus mensajes se reconocen en cualquier idioma del servidor. Hay un test
  de integración con sudo real que lo comprueba.
- **Errores:**
  - `sudo_password_required`: no hay contraseña. La interfaz la pide y
    reintenta.
  - `sudo_wrong_password`: la contraseña no sirve. Se olvida (también de la
    bóveda si estaba recordada) y se pide de nuevo.
  - `sudo_denied`: el usuario no puede usar sudo.

## Registro de acciones

- Ajustes → Registro de acciones muestra cada acción que cambió algo en un
  servidor: fecha, host, módulo, acción, objetivo, resultado y detalle del
  error.
- Nunca guarda contraseñas ni contenido de archivos.
- Se conservan 90 días o 10 000 entradas como máximo.
- Es local: no se exporta ni entra en el respaldo.

## Logs en vivo

Un mismo visor sirve para:

| Fuente | Comando |
|---|---|
| journal | `journalctl -f -n <líneas> -o short-iso [-u <unidad>] [-p <prioridad>]` |
| archivo | `tail -n <líneas> -F -- <ruta>` |
| Docker | `docker logs -f --tail <líneas> --timestamps <contenedor>` |

- **Seguridad:**
  - Los nombres de unidades y contenedores solo admiten letras, números y
    `@._:-/`, y no pueden empezar con `-`.
  - Las rutas van entre comillas.
  - Cualquier fuente puede usar sudo.
- **Funcionamiento:**
  - La salida llega por un canal binario, como la terminal.
  - Al cerrar el visor (o si la interfaz ya no escucha, por ejemplo tras
    recargar) se detiene el comando remoto.
  - El fin del flujo se anuncia con `logs://end`.
