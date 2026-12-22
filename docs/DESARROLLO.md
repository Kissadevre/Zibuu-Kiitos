# Desarrollo

## Requisitos

- Rust 1.99 (fijado en `rust-toolchain.toml`; `rustup` lo instala solo).
- Node 24 (`.nvmrc`) y pnpm vía corepack (`corepack enable`; la versión está en
  `app/package.json` → `packageManager`).
- Linux: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
  libxdo-dev libssl-dev build-essential`. macOS: Xcode Command Line Tools.
  Windows: Visual Studio Build Tools y WebView2.
- Docker para las pruebas de integración.

## Ejecutar

```bash
pnpm -C app install
pnpm -C app tauri dev        # app de escritorio con recarga en caliente
```

`KIITOS_DATA_DIR=/ruta` usa otra carpeta de datos (útil para probar sin tocar
tu bóveda real). `KIITOS_LOG=debug` sube el nivel de logs.

### Interfaz en el navegador (modo simulado)

```bash
VITE_KIITOS_MOCK=1 pnpm -C app dev
# en otra dirección (por ejemplo, una VPN): KIITOS_DEV_HOST=<ip> …
```

El modo simulado reemplaza el backend con `app/src/mock/backend.ts`
(`@tauri-apps/api/mocks`) y datos ficticios. No se incluye en el build de
producción.

## Pruebas

| Qué | Comando |
|---|---|
| Rust (unitarias) | `cargo test --workspace` |
| Formato y lint | `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` |
| Dependencias | `cargo deny check` |
| Integración (OpenSSH, SFTP, sudo, bases de datos) | `scripts/test-integration.sh [-p crate]` |
| Zabbix 7.0 real | `scripts/test-zabbix.sh` |
| Frontend | `pnpm -C app lint` · `type-check` · `test --run` · `build` |
| E2E en navegador (modo simulado) | `E2E_BASE_URL=http://localhost:1420 pnpm -C app e2e` con el servidor de desarrollo levantado |

Los scripts de integración levantan contenedores con un proyecto Compose
temporal, sin volúmenes (`tmpfs`), y los borran al terminar.

## Tipos compartidos

Los tipos de Rust que cruzan el IPC derivan `ts_rs::TS`. Tras cambiarlos:

```bash
scripts/gen-bindings.sh
```

y actualiza el contrato `app/src/api/index.ts` ([ADR 0006](adr/0006-contrato-ipc-ts-rs.md)).

## Releases

```bash
cargo xtask release --channel beta            # muestra la próxima versión
cargo xtask release --channel beta --write    # actualiza Cargo.toml, VERSION y CHANGELOG
```

Después: `cargo update -w`, commit `chore(release): <versión>`, etiqueta con
la versión (`git tag 26W52A-0.1.0-beta.1`) y push de la etiqueta. El workflow
`release` compila los tres sistemas, publica la release y actualiza los
manifiestos del updater ([RELEASES](RELEASES.md), [ADR 0007](adr/0007-updater-manifiestos.md)).
