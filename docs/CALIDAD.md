# Calidad: pruebas y CI

## Rust

- `cargo fmt --check` y `cargo clippy --workspace --all-targets -- -D warnings`.
- **Unitarias** en cada crate: herencia de configuración de hosts, cifrado y
  descifrado de la bóveda, parsers (`ssh_config`, CSV, JSON de exportación),
  cálculo de uptime con huecos, reglas de alertas, cálculo de versiones.
- **Integración con Docker** (solo en el runner Linux de CI y en local):
  - servidor OpenSSH de pruebas: contraseña, llaves de cada tipo, host key que
    cambia, jump host, port forwarding, SFTP (subida, descarga, reanudación,
    remoto↔remoto entre dos contenedores);
  - MariaDB 11.4, PostgreSQL 17 y Redis 7 para los checks de base de datos;
  - Zabbix 7.0 LTS real (`scripts/test-zabbix.sh`): versión, token, hosts,
    ítems, historial, tendencias, problemas y acknowledge;
  - pendiente: un DNS de prueba (hoy cubierto con tests unitarios).
  Las bases de datos y Zabbix usan `tmpfs` en lugar de volúmenes, así que no
  queda nada en Docker al terminar.
  Los contenedores usan proyectos Compose temporales y se eliminan al
  terminar: `scripts/test-integration.sh [-p crate]` levanta
  `tests/docker/compose.yaml` (bastion + target OpenSSH, bases de datos), ejecuta los tests
  `#[ignore]` y lo borra todo. Zabbix se prueba con un servidor JSON-RPC
  simulado dentro de los tests de `kiitos-zabbix`.
- `cargo-deny` (`deny.toml`: advisories, licencias, fuentes) y `osv-scanner`
  sobre `Cargo.lock` y `app/pnpm-lock.yaml`.
- CI comprueba que `aws-lc-rs` y `chrono` no vuelvan al árbol
  ([ADR 0008](adr/0008-ring-y-sin-chrono.md)) y que los bindings TypeScript
  estén actualizados.

## Frontend

- `vue-tsc --noEmit`, ESLint y Prettier.
- **Vitest** para stores, composables y componentes con lógica.
- Comprobación de que todas las claves de i18n usadas existen.

## End-to-end

- `tauri-driver` + WebdriverIO en Linux y Windows (macOS no tiene driver de
  WebDriver para WKWebView).
- Escenarios mínimos por hito: crear bóveda, crear host, conectar al OpenSSH de
  pruebas, ejecutar un comando y verlo en la terminal; luego SFTP, monitores,
  etc.

## CI (GitHub Actions)

| Workflow | Cuándo | Qué hace |
|---|---|---|
| `ci` | push y PR a `development` y `main` | fmt, clippy, tests unitarios y frontend en Ubuntu 24.04, macOS y Windows; integración y E2E en Linux; E2E en Windows |
| `audit` | diario y en PR | `cargo-deny`, `osv-scanner` |
| `release` | etiqueta de versión | compila y firma los artefactos de los tres sistemas, publica la release y actualiza el manifiesto del updater |

## Revisión manual antes de una release estable

- Ubuntu y macOS: instalar desde el artefacto publicado, actualizar desde la
  versión anterior, recorrer los escenarios del hito.
- Windows: E2E de CI; prueba manual en VM antes de la 1.0.
