# Módulo: Automatizaciones

Snippets y flujos de pasos que se ejecutan en uno o varios hosts. Hito 0.6.

## Snippets

- Comandos o scripts guardados con nombre, tags y **variables**
  (`{{nombre}}`, con valor por defecto y opción de pedirlo al ejecutar).
- Se insertan en una terminal abierta o se ejecutan en varios hosts.

## Automatizaciones

Una automatización es una lista ordenada de **pasos** sobre un conjunto de
**destinos**.

### Destinos

Hosts, grupos o tags (o una combinación). Antes de ejecutar, la UI muestra la
lista final de hosts.

### Pasos

| Paso | Qué hace |
|---|---|
| `run` | Ejecuta un comando. |
| `script` | Sube y ejecuta un script (bash/sh) con variables. |
| `upload` | Sube un archivo o carpeta por SFTP. |
| `download` | Descarga un archivo por host (con el nombre del host en la ruta). |
| `wait` | Espera N segundos. |
| `condition` | Continúa, se detiene o salta pasos según el código de salida o la salida del paso anterior. |

### Ejecución

- Concurrencia configurable (cuántos hosts en paralelo).
- "Detener al primer error" o "continuar con los demás hosts".
- Salida en vivo por host, estado y código de salida; vista agregada al final.
- **Confirmación** antes de ejecutar, mostrando destinos y pasos.
- **Simulación** (dry run): muestra destinos y comandos con las variables
  resueltas, sin ejecutar.
- `sudo`: se permite en los comandos; si pide contraseña, se toma de la bóveda
  solo si el usuario lo configuró para ese host.

### Programación

- Expresión cron opcional por automatización.
- Solo corre con la app abierta. Las ejecuciones perdidas siguen
  `missed_run_policy`: **omitir** (por defecto; queda registrada como
  perdida) o **ejecutar una vez** al abrir la app.
- Notificación al terminar (configurable: siempre, solo con errores, nunca).

## Historial

Cada ejecución guarda disparador, estado, duración y, por host, código de
salida y salida recortada (límite configurable).

## Fuera de alcance

Lenguajes de scripting embebidos (Rhai, Lua), flujos con ramas paralelas,
disparadores por eventos de monitoreo (posible después de 1.0).
