# Módulo: Monitoreo

Checks de disponibilidad al estilo Uptime Kuma, ejecutados por la propia app.

## Funcionamiento con la app abierta

Kiitos no tiene daemon ([ADR 0002](../adr/0002-sin-daemon.md)). Los checks
corren mientras la app está abierta, también minimizada en la bandeja.

- Cada periodo observado queda en `app_session`. Si entre dos ticks pasan más de
  2 minutos (suspensión del equipo), empieza uno nuevo y queda un hueco.
- Los periodos sin observar se muestran en gris ("sin datos"), nunca como
  caída.
- El **uptime %** se calcula solo sobre el tiempo observado, y la UI muestra
  también la cobertura (porcentaje del periodo que se observó).
- Al volver de una suspensión, todos los checks se ejecutan pronto con jitter.

## Tipos de check

| Tipo | Configuración | Éxito |
|---|---|---|
| `ping` | host, cantidad de paquetes | respuesta; `degraded` si la latencia o la pérdida superan un umbral |
| `tcp` | host, puerto | conexión aceptada |
| `http` | URL, método, cabeceras, cuerpo, redirecciones, verificar TLS | código esperado (por defecto 200–399), palabra clave presente/ausente, tiempo máximo |
| `dns` | nombre, tipo de registro (A, AAAA, CNAME, MX, TXT, NS, SRV), servidor DNS | respuesta y, opcionalmente, valor esperado |
| `tls` | host, puerto, SNI | certificado válido; `degraded` si vence en menos de N días (por defecto 14) |
| `ssh_command` | host de Kiitos, comando | código de salida esperado y, opcionalmente, salida que contiene un texto |
| `udp` | host, puerto, payload | respuesta recibida (opcional: contenido esperado) |
| `snmp` | host, comunidad (solo v2c), OID | respuesta y comparación opcional del valor |
| `database` | motor (MariaDB/MySQL, PostgreSQL, Redis), conexión, consulta | conexión y consulta correctas |

Las credenciales de checks (comunidad SNMP, usuario de base de datos, cabeceras
con tokens) se guardan en la bóveda.

## Estados y alertas

- Estados: `up`, `down`, `degraded`, `paused`, `pending` (sin datos todavía).
- Reintentos antes de declarar `down` (configurable por monitor).
- Se alerta en los **cambios de estado**, no en cada check. Recordatorio
  opcional si sigue caído cada N minutos.
- Canales: notificación nativa del SO, **webhook** HTTP (JSON con
  plantilla) y **Telegram** (bot + chat).
- Mantenimiento: silencia las alertas de un monitor durante los minutos indicados.

## Interfaz

- Panel con todos los monitores agrupados, estado actual, barra de las últimas
  N comprobaciones y uptime 24 h / 7 d / 30 d.
- Detalle con gráfica de latencia (ECharts), eventos y uptime por periodo.
- Resumen («arriba» y total) al pasar el ratón por el icono de la bandeja.
- Los monitores ligados a un host se ven también en el detalle del host.

## Historial

`check_result` se guarda 30 días; después solo `check_rollup` por hora durante
1 año. Ambos plazos son configurables.

## Plataformas

El ping usa sockets ICMP sin privilegios en Linux y macOS, y el `ping` del sistema
en Windows o si los sockets no están disponibles. Si no es posible, el monitor lo indica y sugiere un check TCP
([multiplataforma](../MULTIPLATAFORMA.md#icmp)).
