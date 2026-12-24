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
- Interfaz en español con vue-i18n listo para otros idiomas.
- **Comunidad cerrada hasta la 1.0**: sin issues, discussions ni
  contribuciones externas. Solo `SECURITY.md` con un contacto para reportar
  vulnerabilidades (hola@zibuu.net). Issues, `CONTRIBUTING.md` y código de conducta se evalúan
  al publicar la 1.0.
- Logo provisional (la "K" celeste de los mockups) hasta decidir el
  definitivo. Sustituido en la 1.2.0 por la
  [identidad de marca](../marca/README.md).
- Toolchain fijado: Rust 1.99 como MSRV (`rust-toolchain.toml` y
  `rust-version`), Node 24 LTS (`.nvmrc`) y pnpm mediante corepack
  (`packageManager` en `package.json`).

## Consecuencias

- Los usuarios de macOS y Windows ven advertencias al instalar; el README
  explica cómo continuar.
- Todo lo que entra al repositorio es público: nada de datos internos,
  credenciales ni configuración de infraestructura propia.
