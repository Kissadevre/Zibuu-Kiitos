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
  - VNC, para la negociación y la autenticación de los escritorios.
  - DNS no tiene servidor de prueba: lo cubren tests unitarios.

  Las bases de datos y Zabbix usan `tmpfs` en lugar de volúmenes, así que no
  queda nada en Docker al terminar.
  Los contenedores usan proyectos Compose temporales y se eliminan al
  terminar: `scripts/test-integration.sh [-p crate]` levanta
  `tests/docker/compose.yaml` (bastion + target OpenSSH, bases de datos), ejecuta los tests
  `#[ignore]` y lo borra todo. Los tests unitarios de `kiitos-zabbix` usan además
  un servidor JSON-RPC simulado.
- `cargo-deny` (`deny.toml`: advisories, licencias, fuentes) y `osv-scanner`
  sobre `Cargo.lock` y `app/pnpm-lock.yaml`.
- CI comprueba que `aws-lc-rs` y `chrono` no vuelvan al árbol
  ([ADR 0008](adr/0008-ring-y-sin-chrono.md)) y que los bindings TypeScript
  estén actualizados.

## Frontend

- `vue-tsc --noEmit` y ESLint.
- **Vitest** para stores, composables y componentes con lógica.
- Comprobación de que los idiomas tienen las mismas claves y parámetros
  ([idiomas](IDIOMAS.md)).

## End-to-end

Se ejecutan en local; CI no los corre.

- Playwright contra la interfaz con el backend simulado: servidor de
  desarrollo con `VITE_KIITOS_MOCK=1` y
  `E2E_BASE_URL=http://localhost:1420 pnpm -C app e2e`
  (detalles en [DESARROLLO](DESARROLLO.md)).
- El mock **no** reproduce el entorno real de Tauri (CSP, `freezePrototype`,
  IPC, canales). En la 1.0.0 eso dejó la terminal vacía en la app instalada
  sin que ningún test fallara.

## App empaquetada

Antes de cada release se prueba la app real, con su frontend embebido:

1. `pnpm -C app build` y
   `cargo build -p kiitos --features tauri/custom-protocol`.
2. Se ejecuta con `KIITOS_DATA_DIR=<temporal>` dentro de
   `dbus-run-session -- xvfb-run -a`. La sesión de D-Bus propia evita que
   single-instance le pase el control a otra instancia abierta.
3. Un gancho temporal, que no se commitea, evalúa un script en la ventana y
   reporta el DOM y los errores. El script crea la bóveda, abre la función
   nueva y comprueba que funcione: por ejemplo, un comando en la terminal y
   su salida.
4. `app/tests/tauri-runtime.test.ts` carga las librerías pesadas con la
   configuración de seguridad de Tauri.

## CI (GitHub Actions)

| Workflow | Cuándo | Qué hace |
|---|---|---|
| `ci` | push y PR a `development` y `main` | frontend (lint, tipos, tests y build) en Ubuntu 24.04; clippy y tests de Rust en Ubuntu, macOS y Windows; formato, bindings, integración y Zabbix en Ubuntu |
| `audit` | diario y en PR | `cargo-deny`, `osv-scanner` |
| `release` | etiqueta de versión | compila y firma los artefactos de los tres sistemas, publica la release y actualiza el manifiesto del updater |

## Revisión manual antes de una release estable

- Ubuntu y macOS: instalar desde el artefacto publicado, actualizar desde la
  versión anterior, recorrer lo que cambió.
- Windows: CI compila y ejecuta los tests; la prueba manual sigue
  [pendiente](PENDIENTES.md#por-comprobar).
