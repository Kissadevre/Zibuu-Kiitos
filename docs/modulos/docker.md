# Docker

Módulo de la barra lateral para ver y operar Docker en un host por SSH, sin
agentes. Plan en [PLAN-1.1 §3](../PLAN-1.1.md#3-panel-de-docker). Las bases
(sudo, registro de acciones y logs) están en
[acciones en servidores](acciones-servidor.md).

## Vista

- **Contenedores:** `docker ps -a` con una plantilla JSON, incluidos los
  detenidos. Las etiquetas de Compose (proyecto, servicio, carpeta y archivos)
  se leen una por una, porque la lista de archivos lleva comas.
- **Agrupación:** por proyecto de Compose; el resto va en «Sin proyecto».
- **CPU y RAM:** `docker stats --no-stream`, cada 5 s, solo mientras el módulo
  está visible.
- **Sin Docker** (`docker_missing`): el host no tiene Docker y se muestra un
  estado vacío.
- **Sin acceso** (el socket rechaza al usuario SSH): se ofrece usar sudo.

## Acciones

Todas piden confirmación y quedan en el registro de acciones.

| Acción | Comando |
|---|---|
| Contenedor: iniciar, detener, reiniciar | `docker start\|stop\|restart <contenedor>` |
| Proyecto: iniciar, detener, reiniciar | `docker start\|stop\|restart` de todos los contenedores con la etiqueta del proyecto (no necesita los archivos de Compose; incluye los servicios con perfil) |
| Proyecto: actualizar | `cd <carpeta> && docker compose -p <proyecto> -f <archivos…> [--env-file …] pull && … up -d`, con la salida en vivo |
| Logs | `docker logs -f --tail <n> --timestamps <contenedor>` en el visor de logs |
| Shell | terminal con `docker exec -it <contenedor>` (`bash`, o `sh` si no hay) |

- **Validación:** los nombres de contenedor y de proyecto se validan (sin
  sintaxis de shell) y las rutas van entre comillas.
- **Qué se actualiza:** exactamente los servicios que ya tienen contenedores
  (se nombran en `pull` y `up -d --no-deps`), también los que usan perfiles,
  sin arrancar dependencias nuevas. Los servicios que ya no están en los
  archivos (contenedores huérfanos) se omiten; si no queda ninguno, la
  actualización se detiene con un error. Si el
  proyecto no tiene contenedores con esa información, se usa la configuración
  por defecto. Un servicio agregado al archivo después del despliegue no se
  inicia desde aquí. Si no se puede leer la metadata del despliegue, la
  actualización no se intenta.
- **Detener:** una actualización detenida a mitad de camino (o por bloquear la
  bóveda) queda en el registro como cancelada.
- **Nunca:** `down -v`, `prune` ni borrar volúmenes, imágenes o redes.

## Shell con sudo

La shell del contenedor es interactiva: no hay forma segura de escribir una
contraseña de sudo en ella. Si el usuario necesita sudo para Docker, la shell
solo funciona con una regla NOPASSWD que cubra `docker` (Kiitos la prueba con
`sudo -n docker version`). Si no la hay, Kiitos responde
`docker_shell_needs_access` y explica que hace falta acceso a Docker sin
contraseña (grupo `docker` o NOPASSWD). El resto de las acciones sí usa la
contraseña de sudo de la bóveda.
