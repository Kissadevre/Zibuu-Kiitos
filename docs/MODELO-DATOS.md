# Modelo de datos

Base SQLite local, gestionada con migraciones `sqlx`. Este documento describe
las entidades y sus relaciones; los tipos exactos se fijan en las migraciones.

Convenciones:

- Claves primarias UUID v7 (`TEXT`), ordenables por fecha de creación.
- Fechas en UTC, en milisegundos Unix (`INTEGER`).
- `created_at` y `updated_at` en casi todas las tablas de configuración; no se
  repiten abajo.
- Todo secreto vive en `secret` cifrado; las demás tablas guardan solo su `id`
  ([seguridad](SEGURIDAD.md)).

## Diagrama

```
host_group ─┬─< host >── identity ──> secret
       │     │  └── jump_host (host)
       │     ├─< port_forward
       │     ├─< monitor ─< check_result
       │     │            └─< check_rollup
       │     └── zabbix_link >── zabbix_server ──> secret
       └─< host_group (hijos)

ssh_key ──> secret            known_host
snippet / automation ─< automation_step
automation ─< automation_run ─< automation_run_host
notification_channel ──> secret      monitor >─< notification_channel
app_session                          setting
```

## Bóveda y secretos

| Tabla | Campos | Notas |
|---|---|---|
| `vault_meta` | `data` (JSON: `version`, `kdf` con los parámetros de Argon2id, `salt`, `dek_nonce`, `wrapped_dek`) | Una fila. Ver [seguridad](SEGURIDAD.md). |
| `secret` | `id`, `kind` (`password`, `private_key`, `passphrase`, `api_token`, `channel_config`…), `nonce`, `ciphertext` | Cifrado con la DEK. |

## Hosts

| Tabla | Campos |
|---|---|
| `host_group` | `id`, `parent_id`, `name`, `color`, `sort`, valores por defecto heredables: `default_port`, `default_username`, `default_identity_id` |
| `host` | `id`, `group_id`, `name`, `address`, `port`, `username`, `auth_method` (`password`, `key`, `agent`, `identity`, `ask`), `identity_id`, `key_id`, `password_secret_id`, `sudo_secret_id` (contraseña de sudo recordada, 1.1), `jump_host_id`, `agent_forwarding`, `keepalive_secs`, `env` (JSON), `startup_command`, `terminal_profile_id`, `color`, `notes`, `favorite`, `os_hint` (sistema detectado) |
| `tag`, `host_tag` | etiquetas libres por host |
| `identity` | `id`, `name`, `username`, `auth_method`, `key_id`, `password_secret_id` (credenciales reutilizables entre hosts) |
| `port_forward` | `id`, `host_id`, `kind` (`local`, `remote`, `dynamic`), `bind_address`, `bind_port`, `target_host`, `target_port`, `auto_start` |
| `known_host` | `id`, `host_pattern` (`host:puerto`), `key_type`, `fingerprint_sha256`, `public_key`, `first_seen`, `last_seen` |

Los valores nulos de un host se heredan del grupo y, si no, de sus ancestros.

## Llaves

| Tabla | Campos |
|---|---|
| `ssh_key` | `id`, `name`, `algorithm` (`ed25519`, `rsa`, `ecdsa-p256`, `ecdsa-p384`), `bits`, `comment`, `fingerprint_sha256`, `public_key` (OpenSSH), `private_secret_id`, `has_passphrase`, `passphrase_secret_id` |

## Terminal

| Tabla | Campos |
|---|---|
| `terminal_profile` | `id`, `name`, `theme`, `font_family`, `font_size`, `cursor_style`, `scrollback`, `copy_on_select`, `bell` |
| `local_shell` | `id`, `name`, `program`, `args`, `cwd`, `env` (perfiles de terminal local) |

Ninguna de las dos se usa todavía ([PENDIENTES](PENDIENTES.md)): la terminal toma
su aspecto y su shell local de los ajustes.

## SFTP

| Tabla | Campos |
|---|---|
| `sftp_bookmark` | `id`, `host_id` (nulo: este equipo), `path`, `name` |
| `transfer_log` | `id`, `source`, `destination`, `bytes`, `status`, `error`, `started_at`, `finished_at` (las últimas 500; la cola activa vive en memoria) |

## Monitoreo

| Tabla | Campos |
|---|---|
| `monitor` | `id`, `name`, `kind` (`ping`, `tcp`, `http`, `dns`, `tls`, `ssh_command`, `udp`, `snmp`, `database`), `host_id` (opcional), `target`, `config` (JSON por tipo), `interval_secs`, `timeout_secs`, `retries`, `retry_interval_secs`, `enabled`, `group_name`, `secret_id`, `paused_until` (mantenimiento), `reminder_minutes` |
| `monitor_channel` | `monitor_id`, `channel_id` |
| `check_result` | `monitor_id`, `ts_ms`, `status` (`up`, `down`, `degraded`), `latency_ms`, `message`, `data` (JSON opcional) |
| `check_rollup` | `monitor_id`, `hour_ts_ms`, `up_count`, `down_count`, `degraded_count`, `observed_ms`, `latency_avg`, `latency_p95`, `latency_max` |
| `monitor_event` | `monitor_id`, `ts_ms`, `from_status`, `to_status`, `message`, `notified` (cambios de estado y alertas enviadas) |
| `app_session` | `id`, `started_at_ms`, `ended_at_ms`, `kind` (siempre `running`): periodos observados; lo que queda entre dos es un hueco |

Retención por defecto: `check_result` 30 días; `check_rollup` 1 año. Una tarea
de mantenimiento genera los resúmenes por hora y borra lo vencido.

## Zabbix

| Tabla | Campos |
|---|---|
| `zabbix_server` | `id`, `name`, `url`, `token_secret_id`, `verify_tls`, `poll_interval_secs`, `min_severity_notify`, `api_version` (detectada) |
| `zabbix_link` | `host_id`, `zabbix_server_id`, `zabbix_hostid`, `match_kind` (`auto`, `manual`) |

Los datos de Zabbix (problemas, ítems, historial) no se guardan: se consultan y
se mantienen en una caché en memoria.

## Automatizaciones

| Tabla | Campos |
|---|---|
| `snippet` | `id`, `name`, `script`, `shell`, `variables` (JSON), `tags` |
| `automation` | `id`, `name`, `description`, `targets` (JSON: hosts, grupos, tags), `variables` (JSON), `schedule` (cron, opcional), `missed_run_policy` (`skip`, `run_once`), `concurrency`, `stop_on_error`, `notify` (cuándo avisa al terminar), `enabled`, `last_scheduled_at` |
| `automation_step` | `id`, `automation_id`, `position`, `kind` (`run`, `script`, `upload`, `download`, `wait`, `condition`), `config` (JSON) |
| `automation_run` | `id`, `automation_id`, `trigger_kind`, `status`, `started_at`, `finished_at` |
| `automation_run_host` | `run_id`, `host_id`, `host_name`, `status`, `exit_code`, `output` (recortada), `started_at`, `finished_at` |

## Alertas y ajustes

| Tabla | Campos |
|---|---|
| `notification_channel` | `id`, `kind` (`native`, `webhook`, `telegram`), `name`, `config` (no secreta), `secret_id` (URL con token, token del bot), `enabled` |
| `setting` | `key`, `value` (JSON) |

## Acciones en servidores (1.1)

Migración `0002_server_actions.sql` ([ADR 0010](adr/0010-acciones-en-servidores.md)).

| Tabla | Campos |
|---|---|
| `audit_log` | `id`, `ts`, `host_id` (sin clave foránea: la entrada sobrevive al host), `host_name`, `module` (`editor`, `docker`, `system`, `minecraft`), `action`, `target`, `ok`, `detail` (nunca secretos ni contenido de archivos) |

`audit_log` guarda 90 días o 10 000 entradas como máximo, y no entra en el
respaldo ni en la exportación.

Migración `0003_log_favorites.sql`:

| Tabla | Campos |
|---|---|
| `log_favorite` | `id`, `host_id`, `label`, `path` (absoluta), `sudo`, `created_at`; única por `(host_id, path)` |

Migración `0004_minecraft.sql`:

| Tabla | Campos |
|---|---|
| `minecraft_server` | `id`, `name`, `host_id` (borrado en cascada con el host), `mode` (`ssh`, `direct`), `rcon_host`, `rcon_port`, `password_secret_id`, `server_dir`, `log_path`, `log_sudo`, `completions` (JSON) |
| `minecraft_history` | `id`, `server_id`, `command`, `ts` (500 por servidor; fuera del respaldo) |

Migración `0005_vnc.sql`:

| Tabla | Campos |
|---|---|
| `vnc_desktop` | `id`, `name`, `host_id` (borrado en cascada con el host), `mode` (`ssh`, `direct`), `vnc_host`, `vnc_port`, `password_secret_id`, `quality`, `compression` |
| `vnc_mosaic` | `id`, `name`, `columns` (0 = automático), `quality`, `compression` |
| `vnc_mosaic_item` | `id`, `mosaic_id`, `desktop_id` (borrado en cascada con ambos), `position`; único por mosaico y escritorio |

Migración `0006_workspaces.sql` ([sesión y espacios](modulos/aplicacion.md#sesión-y-espacios-guardados)):

| Tabla | Campos |
|---|---|
| `last_session` | Una sola fila: `layout` (JSON), `updated_at`; fuera del respaldo |
| `saved_workspace` | `id`, `name`, `layout` (JSON), `created_at`, `updated_at` |

`layout` guarda el orden de las pestañas, los identificadores de hosts,
escritorios y mosaicos, las rutas abiertas en el editor y los nombres de
contenedores. No lleva claves foráneas: al abrirlo se omite lo que ya no existe.
