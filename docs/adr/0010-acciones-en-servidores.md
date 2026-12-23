# ADR 0010: Acciones en servidores con sudo, confirmaciones y auditoría

- Estado: Aceptado
- Fecha: 2026-12-22

## Contexto

En la 1.1, Kiitos pasa de observar servidores a cambiarlos: Docker, servicios
de systemd, edición de archivos y comandos RCON. Muchas de esas acciones
requieren permisos de administrador.

## Decisión

- **sudo:**
  - Primero se prueba `sudo -n` (NOPASSWD).
  - Si hace falta contraseña, se pide una vez por host. Opcionalmente se
    guarda en la bóveda; si no, vive en memoria hasta el bloqueo.
  - Se envía solo por stdin (`sudo -S -p ''`).
- **Confirmaciones:**
  - Toda acción que cambia algo pide confirmación.
  - Detener, reiniciar o deshabilitar unidades críticas (acceso SSH, VPN,
    red, docker) exige escribir el nombre de la unidad.
- **Fuera de alcance siempre:** `docker compose down -v`, `system prune` y
  borrar volúmenes, imágenes o redes.
- **Auditoría local:**
  - Cada acción que cambia algo se registra con fecha, host, módulo,
    acción, objetivo y resultado.
  - Nunca se registran secretos ni contenido de archivos.
  - Retención: 90 días o 10 000 entradas.
  - No se exporta ni entra en el respaldo.

## Consecuencias

- Una contraseña de sudo guardada en la bóveda tiene la misma protección que
  las contraseñas SSH.
- El registro permite reconstruir qué hizo Kiitos en un servidor, pero es
  local: no sustituye la auditoría del propio servidor.
