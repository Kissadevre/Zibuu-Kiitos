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
  - Zabbix 7.0 y la última versión estable: login por token, problemas,
    ítems, historial y acknowledge;
  - MariaDB, PostgreSQL y Redis para los checks de base de datos;
  - servidor DNS y HTTP de prueba para los checks.
  Los contenedores usan proyectos Compose temporales y se eliminan al
  terminar.
- `cargo-deny` (advisories, licencias, fuentes) y `osv-scanner` sobre
  `Cargo.lock` y `pnpm-lock.yaml`.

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
