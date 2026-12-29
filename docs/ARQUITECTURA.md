# Arquitectura

## Vista general

Kiitos es una app [Tauri 2](https://tauri.app): un proceso Rust que contiene
toda la lógica y una WebView que muestra la interfaz en Vue 3.

```
┌──────────────────── WebView (Vue 3 + TypeScript) ────────────────────┐
│ PrimeVue (Aura) · Tailwind (layout) · Pinia · vue-router · vue-i18n  │
│ xterm.js (terminal) · ECharts (gráficas)                             │
│ Solo maneja metadatos: nunca recibe secretos                         │
└──────────────── Tauri IPC: commands + events + channels ─────────────┘
┌──────────────────────── Proceso Rust (tokio) ────────────────────────┐
│ app (Tauri): commands, estado, bandeja, updater, notificaciones      │
│ ├─ kiitos-core       modelos, errores, ajustes, base de datos        │
│ ├─ kiitos-vault      contraseña maestra, cifrado, keyring            │
│ ├─ kiitos-ssh        sesiones, PTY, forwarding, agente, known_hosts  │
│ ├─ kiitos-sftp       transferencias, cola                            │
│ ├─ kiitos-term-local terminal local (PTY del SO)                     │
│ ├─ kiitos-monitor    motor de checks, historial, alertas             │
│ ├─ kiitos-zabbix     cliente JSON-RPC de Zabbix                      │
│ ├─ kiitos-rcon       cliente RCON (consola de Minecraft)             │
│ ├─ kiitos-vnc        negociación y autenticación VNC (escritorios)   │
│ ├─ kiitos-automation flujos, ejecución multi-host, cron              │
│ ├─ kiitos-portable   importar/exportar (JSON, ssh_config, CSV)       │
│ ├─ kiitos-stats      resumen del servidor (CPU, memoria, discos…)    │
│ └─ kiitos-i18n       textos que escribe Rust, por idioma             │
│ SQLite (sqlx) en el directorio de datos del usuario                  │
└──────────────────────────────────────────────────────────────────────┘
```

Los crates no dependen de Tauri, salvo `app`. Así se pueden probar solos.

## Estructura del repositorio

```
Zibuu-Kiitos/
├── Cargo.toml                 # workspace
├── crates/
│   ├── kiitos-core/
│   ├── kiitos-vault/
│   ├── kiitos-ssh/
│   ├── kiitos-sftp/
│   ├── kiitos-term-local/
│   ├── kiitos-monitor/
│   ├── kiitos-zabbix/
│   ├── kiitos-rcon/
│   ├── kiitos-vnc/
│   ├── kiitos-automation/
│   ├── kiitos-portable/
│   ├── kiitos-stats/
│   └── kiitos-i18n/
├── app/
│   ├── src-tauri/             # crate `kiitos` (binario Tauri)
│   │   ├── src/commands/      # un módulo por área: hosts, ssh, sftp…
│   │   ├── capabilities/      # permisos de Tauri por ventana
│   │   └── tauri.conf.json
│   ├── src/                   # Vue 3
│   │   ├── api/               # contrato con Rust: commands y eventos
│   │   ├── views/             # una pantalla por módulo
│   │   ├── components/
│   │   ├── stores/            # Pinia
│   │   ├── theme/             # tokens de color y medidas
│   │   ├── locales/           # un JSON por módulo, en es/ y en/
│   │   ├── mock/              # backend simulado para el navegador
│   │   └── bindings/          # tipos TS generados desde Rust
│   ├── tests/                 # Vitest
│   ├── e2e/                   # Playwright
│   ├── package.json           # pnpm
│   └── vite.config.ts
├── crates/kiitos-core/migrations/  # sqlx, SQL versionado
├── xtask/                     # `cargo xtask release` (versionado)
├── tests/docker/              # OpenSSH, VNC, bases de datos y Zabbix de pruebas
├── scripts/                   # gen-bindings.sh, test-integration.sh
├── docs/
├── VERSION                    # versión de release (ver RELEASES.md)
└── .github/workflows/
```

## Comunicación entre Vue y Rust

| Mecanismo | Uso |
|---|---|
| **Commands** (`invoke`) | Petición/respuesta: CRUD de hosts, abrir sesión, iniciar transferencia, ejecutar automatización. |
| **Channels** (`tauri::ipc::Channel`) | Flujos de alto volumen y ordenados por sesión: datos de terminal, progreso de transferencias, salida de automatizaciones. |
| **Events** (`emit`) | Avisos globales: estado de checks, bóveda bloqueada, problemas nuevos de Zabbix, actualización disponible. |

Reglas:

- Los tipos de commands, eventos y DTOs se definen en Rust y se generan para
  TypeScript con `ts-rs` (`scripts/gen-bindings.sh` → `app/src/bindings/`).
  El contrato de commands y eventos está en `app/src/api/index.ts`
  ([ADR 0006](adr/0006-contrato-ipc-ts-rs.md)).
- Ningún command devuelve un secreto. Para conectarse, Vue envía el `host_id`;
  el backend resuelve credenciales en la bóveda.
- Los errores viajan como un enum serializado (`código` + parámetros) y el
  texto lo pone vue-i18n.
- Las capabilities de Tauri se limitan a lo necesario: sin acceso genérico al
  sistema de archivos ni a `shell` desde la WebView.

## Datos de terminal

Cada sesión de terminal tiene un `session_id`. La salida del PTY remoto o local
viaja por un `Channel` en bloques de bytes (con un pequeño agrupamiento por
tiempo para no saturar el IPC). La entrada del teclado y los cambios de tamaño
van por commands. El broadcast replica la entrada en las sesiones elegidas
desde Rust.

## Concurrencia

- Un runtime `tokio` multihilo compartido.
- Cada sesión SSH es una tarea con su propio canal de órdenes.
- El motor de monitoreo agenda cada check con su intervalo, con un límite de
  checks simultáneos (semáforo configurable) y jitter para no disparar todo a
  la vez.
- Las transferencias SFTP usan una cola con concurrencia configurable.
- Al bloquearse la bóveda, las sesiones abiertas siguen vivas, pero no se
  pueden abrir nuevas hasta desbloquear.

## Persistencia

- SQLite con `sqlx`, migraciones en `crates/kiitos-core/migrations/` aplicadas al iniciar.
- Modo WAL; una sola conexión de escritura.
- Ubicación: directorio de datos de la plataforma (`directories`):
  `~/.local/share/kiitos` en Linux, `~/Library/Application Support/net.zibuu.kiitos`
  en macOS y `%APPDATA%\zibuu\kiitos\data` en Windows.
- Modelo completo en [MODELO-DATOS.md](MODELO-DATOS.md).

## Dependencias principales (Rust)

| Necesidad | Crate | Nota |
|---|---|---|
| Desktop | `tauri` 2 + plugins `updater`, `notification`, `dialog`, `window-state`, `single-instance`, `autostart`, `process`, `opener`, `clipboard-manager` | |
| Async | `tokio` | |
| SSH | `russh` | Con `ring` ([ADR 0008](adr/0008-ring-y-sin-chrono.md)). |
| SFTP | `russh-sftp` | |
| Llaves | `ssh-key` | Generación y formatos OpenSSH, PEM y PuTTY. |
| Terminal local | `portable-pty` | ConPTY en Windows. |
| Base de datos | `sqlx` (SQLite) | |
| Cifrado | `argon2`, `chacha20poly1305`, `zeroize`, `secrecy` | |
| Keyring | `keyring` | |
| HTTP | `reqwest` (rustls con `ring`) | Checks HTTP, Zabbix, webhooks, Telegram. |
| DNS | `hickory-resolver` | |
| ICMP | `surge-ping` (Linux/macOS) y `ping` del sistema (Windows y respaldo) | Ver [multiplataforma](MULTIPLATAFORMA.md). |
| TLS | `rustls`, `x509-parser` | Check de certificados. |
| SNMP | cliente v2c propio (`kiitos-monitor::snmp`) | v3 [pendiente](PENDIENTES.md). |
| Bases de datos (checks) | `sqlx` (MySQL, Postgres), `redis` | |
| Cron | `croner` + `jiff` | Sin `chrono` ([ADR 0008](adr/0008-ring-y-sin-chrono.md)). |
| Logs | `tracing` + `tracing-appender` | Rotación diaria, sin secretos. |

Las versiones exactas están en `Cargo.lock` y `app/pnpm-lock.yaml`, y pasan por la
revisión de dependencias (`cargo-deny`, `osv-scanner`).

## Dependencias principales (frontend)

Vue 3, TypeScript, Vite, pnpm, PrimeVue (tema Aura, modo styled), Tailwind CSS
(solo layout y espaciado), Pinia, vue-router, vue-i18n, xterm.js (addons fit,
webgl, search, web-links, unicode11), ECharts, CodeMirror 6 (editor), noVNC
(escritorios), Vitest.
