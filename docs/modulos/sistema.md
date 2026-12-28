# Sistema: resumen, servicios y logs

Módulo de la barra lateral con tres pestañas: Resumen, Servicios y Logs. Planes
en [PLAN-1.3 §2](../PLAN-1.3.md#2-panel-del-servidor) y
[PLAN-1.1 §4](../PLAN-1.1.md#4-servicios-y-logs). Las bases (sudo, registro de
acciones y logs en vivo) están en [acciones en servidores](acciones-servidor.md).

## Resumen

- **Datos:** sistema, CPU (total y por núcleo), carga, memoria, swap, discos
  (espacio e inodos), red por interfaz y los 10 procesos que más CPU y memoria
  usan. Es solo lectura.
- **Lectura:** `system_stats` ejecuta un solo comando (`read.sh` del paquete
  `kiitos-stats`) con `sh`, sin sudo ni nada instalado en el servidor. Lee
  `/proc`, `df`, `ps` y `/etc/os-release`; funciona con herramientas GNU y
  BusyBox.
- **Porcentajes y tráfico:** salen de comparar dos lecturas. La primera toma dos
  muestras con 1 s de diferencia; las siguientes usan la anterior si tiene
  entre 1 y 90 s y es de la misma conexión.
- **Frecuencia:** cada 5 s (de 2 a 60, `stats_interval_secs`) y solo mientras el
  resumen se ve. Las gráficas guardan 10 minutos en memoria.
- **Detalle del host:** una lectura con `only_connected`, que nunca abre una
  conexión, y un botón para actualizar.
- **Discos:** no salen los sistemas de archivos virtuales ni un mismo disco
  montado en otro sitio. El porcentaje es el de `df`,
  con 100 % como máximo. Aviso al 80 % y al 90 %.
- **Procesos:** 100 % es un núcleo entero, como en `top`.
- **Reinicio pendiente:** solo en Debian y derivados
  (`/var/run/reboot-required`); en los demás, «No disponible».
- **Errores:** `stats_unsupported` si no es Linux y `stats_failed` si el servidor
  no deja ejecutar el comando o no responde en 30 s.

## Servicios (systemd)

- **Lista:**
  - Fuente: `systemctl list-units --type=service --all --plain --no-legend`,
    combinada con `systemctl list-unit-files --type=service --plain
    --no-legend`. El formato `--plain` funciona en cualquier versión de
    systemd; `--output=json` no.
  - Así aparecen también los servicios instalados pero no cargados (por
    ejemplo, los deshabilitados). Las plantillas (`algo@.service`) y los
    alias no se listan; el estado de una instancia (`wg-quick@wg0`) que
    no aparece por nombre se consulta con `systemctl is-enabled`.
  - Leer no necesita sudo.
- **Detalle:** `systemctl status --no-pager -n 30 -- <unidad>`.
- **Acciones:** start, stop, restart, reload, enable y disable, con
  `systemctl <acción> -- <unidad>` a través de sudo. Cada una queda en el
  registro de acciones. Una unidad habilitada solo para este arranque
  (`enabled-runtime`) se deshabilita con `--runtime`.
- **Unidades críticas:** ssh/sshd, OpenVPN, WireGuard (`wg-quick@…`),
  networking, NetworkManager, systemd-networkd, systemd-resolved, docker y
  containerd. Para detenerlas, reiniciarlas o deshabilitarlas hay que escribir
  el nombre de la unidad; el backend también lo exige (`confirm_required`).
- **Nombres:** se validan (letras, números y `@._:-\`, sin empezar con `-`;
  la barra invertida aparece en los nombres escapados de systemd, `\xNN`) y
  se completa `.service` si falta.

## Logs

| Fuente | Comando |
|---|---|
| journal | `journalctl -f -n <líneas> -o short-iso [-u <unidad>] [-p <prioridad>]` |
| archivo | `tail -n <líneas> -F -- <ruta>` |
| Docker | `docker logs -f --tail <líneas> --timestamps <contenedor>` |

- Cualquier fuente puede usar sudo.
- Varias fuentes pueden estar abiertas a la vez, cada una en su panel.
- **Archivos favoritos por host:** tabla `log_favorite` (ruta absoluta,
  etiqueta y si usa sudo). Entran en el respaldo y, al combinar, se agregan
  solo para hosts nuevos.
- Desde un monitor con host, «Ver logs» abre el journal de ese host.
