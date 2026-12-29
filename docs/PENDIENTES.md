# Pendientes

Decisiones abiertas. Al cerrarse, pasan a un ADR o al documento que
corresponda y se borran de aquí.

## Por decidir

| Tema | Opciones / propuesta |
|---|---|
| Servicio de reportes de errores (opt-in) | GlitchTip autoalojado o Sentry SaaS. Hoy no se envía nada |
| Abrir la comunidad (issues, contribuciones, código de conducta) | Quedó por evaluar al publicar la 1.0 ([ADR 0005](adr/0005-proyecto-publico.md)); sigue cerrada |
| Firma de código (Apple Developer, certificado Windows) | Hoy sin firma; según demanda |
| Builds ARM64 (Windows, Linux) | Según demanda |
| SNMP v3 | Hoy solo v2c; falta v3 (auth/priv) |

## Por comprobar

- Importar llaves `.ppk` reales de PuTTY: la librería las admite, falta probarlas.
- Kiitos en un Windows real: CI compila y ejecuta los tests, pero no prueba la
  interfaz.

## Límites conocidos

- SFTP: detectar ciclos antes de ofrecer «seguir enlaces simbólicos» (hoy la
  app nunca los sigue).
- Importar `ProxyJump` con varios saltos o con usuario/puerto propios (hoy se
  toma el primer salto y se avisa).
- Uptime de 7 y 30 días ponderado por tiempo (hoy se calcula por número de
  checks, que es una aproximación cuando el intervalo cambia).

- Perfiles de terminal y de shell local: las tablas existen, pero no hay pantalla
  para crearlos; se usan los ajustes generales de la terminal.

## Tareas no técnicas

- Respaldar offline la llave de firma del updater
  (`~/.config/kiitos-release/updater.key`); ya está como secret
  `TAURI_SIGNING_PRIVATE_KEY` en GitHub.

## Escritorios (VNC)

- **Otros tipos de autenticación:** VeNCrypt (TLS), Apple Remote Desktop y
  Tight quedan para más adelante ([ADR 0011](adr/0011-vnc.md)).

## Dependencias

- **Avisos «sin mantenimiento» aceptados hasta el 2027-01-22**
  (`osv-scanner.toml`, decisión del responsable del 2026-12-23):
  - `zvariant`, `zvariant_derive` y `zbus_names` llegan por `zbus` (llavero
    de Linux y plugins de Tauri de notificaciones, opener e instancia única).
  - `chrono` solo figura en `Cargo.lock` como dependencia opcional de
    `croner`, que Kiitos compila con `jiff`.
  - Ninguno es una vulnerabilidad. Al vencer, revisar si `zbus`, Tauri o
    `croner` ya los resolvieron; si no, decidir de nuevo.
