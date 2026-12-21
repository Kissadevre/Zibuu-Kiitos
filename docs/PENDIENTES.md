# Pendientes

Decisiones abiertas. Al cerrarse, pasan a un ADR o al documento que
corresponda y se borran de aquí.

## Por decidir

| Tema | Opciones / propuesta | Cuándo |
|---|---|---|
| Servicio de reportes de errores (opt-in) | GlitchTip autoalojado o Sentry SaaS | antes de 0.1 estable |
| Publicación de los manifiestos del updater | asset de una release fija o GitHub Pages | spike de fase 0 |
| Generación de tipos TS | `specta` + `tauri-specta` o `ts-rs` | spike de fase 0 |
| Importar `.ppk` y PEM cifrado | según soporte de `ssh-key` o una librería aparte | spike de fase 0 |
| SNMP | propuesta: v2c y v3; elegir crate | 0.4 |
| Motores de los checks de base de datos | propuesta: MariaDB/MySQL, PostgreSQL, Redis | 0.4 |
| Builds ARM64 (Windows, Linux) | según demanda | después de 1.0 |
| Firma de código (Apple Developer, certificado Windows) | sin firma al inicio | antes de 1.0 o según demanda |
| Traducción al inglés | estructura i18n lista desde el inicio | 1.0 |
| Logo e icono definitivos | provisional: la "K" celeste de los mockups; el definitivo antes de 1.0 | antes de 1.0 |
| Comunidad (issues, contribuciones, código de conducta) | cerrado hasta 1.0 ([ADR 0005](adr/0005-proyecto-publico.md)) | 1.0 |

## Tareas no técnicas

- Generar y respaldar offline la llave de firma del updater.
