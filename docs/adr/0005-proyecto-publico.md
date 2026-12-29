# ADR 0005: Proyecto público, licencia y distribución

- Estado: Aceptado
- Fecha: 2026-12-21

## Decisión

- Repositorio público `Zibuu-Kiitos` en GitHub.
- Licencia dual `MIT OR Apache-2.0`, la convención del ecosistema Rust.
- Identificador `net.zibuu.kiitos`; ejecutable `kiitos`.
- Sistemas: Windows 11, macOS 13+ y Ubuntu 24.04+.
- Instaladores sin firma de código al inicio; actualizaciones firmadas con la
  llave del updater de Tauri.
- Sin telemetría. Reportes de errores solo opt-in (servicio pendiente).
- Documentación técnica en español (`docs/`); `README.md` en inglés y
  `README.es.md` en español; commits en inglés (Conventional Commits).
- Interfaz en español e inglés (inglés desde la 1.3.0; [idiomas](../IDIOMAS.md)).
- **Comunidad cerrada**: sin issues, discussions ni
  contribuciones externas. Solo `SECURITY.md` con un contacto para reportar
  vulnerabilidades (hola@zibuu.net). Con la 1.0 publicada sigue cerrada; abrirla
  está [por decidir](../PENDIENTES.md#por-decidir).
- Logo: la [identidad de marca](../marca/README.md), desde la 1.2.0.
- Toolchain fijado: Rust 1.99 como MSRV (`rust-toolchain.toml` y
  `rust-version`), Node 24 LTS (`.nvmrc`) y pnpm mediante corepack
  (`packageManager` en `package.json`).

## Consecuencias

- Los usuarios de macOS y Windows ven advertencias al instalar; la
  [guía de uso](../USUARIO.md#instalación) explica cómo continuar.
- Todo lo que entra al repositorio es público: nada de datos internos,
  credenciales ni configuración de infraestructura propia.
