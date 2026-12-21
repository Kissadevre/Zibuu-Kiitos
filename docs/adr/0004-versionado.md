# ADR 0004: Versión con semana ISO, rama y commit

- Estado: Aceptado
- Fecha: 2026-12-21

## Contexto

Se quiere identificar de un vistazo cuándo salió una versión, de qué rama y de
qué commit, con el mismo formato que otros proyectos del responsable:
`26W51AG-MAIN-6.17.0-b8832a1`. Además, el instalador y el updater de Tauri
exigen SemVer puro.

## Decisión

- Versión visible: `<YY>W<ww><letra>-<RAMA>-<SemVer>-<commit7>`, con semana
  ISO 8601, letra de release dentro de la semana (A…Z, AA…), rama en
  mayúsculas.
- La letra la consume cada release publicada, beta o estable.
- Betas desde `development` (`-DEVELOPMENT-`, SemVer con `-beta.N`, GitHub
  pre-release); estables desde `main` (`-MAIN-`).
- `VERSION` guarda `<YY>W<ww><letra>-<SemVer>`; rama y commit los agrega
  `build.rs`.
- `Cargo.toml` y `tauri.conf.json` llevan solo la SemVer.
- Primera versión: `0.1.0` (`26W52A-MAIN-0.1.0` si se publica en la semana 52
  de 2026).
- Windows solo con NSIS, porque MSI no admite pre-releases no numéricas.

Detalle en [RELEASES](../RELEASES.md).

## Consecuencias

- Dos representaciones de la versión que deben coincidir; un test de CI lo
  comprueba.
- Las etiquetas de Git no siguen el prefijo `v<semver>`; las herramientas que
  lo esperen se configuran aparte.
