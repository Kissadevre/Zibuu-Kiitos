# Pendientes

Decisiones abiertas. Al cerrarse, pasan a un ADR o al documento que
corresponda y se borran de aquí.

## Por decidir

| Tema | Opciones / propuesta | Cuándo |
|---|---|---|
| Servicio de reportes de errores (opt-in) | GlitchTip autoalojado o Sentry SaaS | antes de 0.1 estable |
| Verificar importación `.ppk` con llaves reales de PuTTY | `russh` la soporta (`key-encryption`); falta probar archivos reales | antes de 1.0 |
| SNMP v3 | v2c implementado; v3 (auth/priv) pendiente | después de 1.0 |
| Builds ARM64 (Windows, Linux) | según demanda | después de 1.0 |
| Firma de código (Apple Developer, certificado Windows) | sin firma al inicio | antes de 1.0 o según demanda |
| Traducción al inglés | estructura i18n lista desde el inicio | 1.0 |
| Logo e icono definitivos | provisional: la "K" celeste de los mockups; el definitivo antes de 1.0 | antes de 1.0 |
| Crates sin mantenimiento (RUSTSEC-2026-0370/0371/0372: `zvariant`, `zbus_names`; entran por plugins de Tauri y `keyring` en Linux) | aviso informativo, sin vulnerabilidad ni arreglo publicado; decidir esperar a upstream o ignorar con vencimiento | antes de 1.0 |
| Comunidad (issues, contribuciones, código de conducta) | cerrado hasta 1.0 ([ADR 0005](adr/0005-proyecto-publico.md)) | 1.0 |

## Por hacer antes de 1.0

- SFTP: detectar ciclos antes de ofrecer «seguir enlaces simbólicos» (hoy la
  app nunca los sigue).
- Importar `ProxyJump` con varios saltos o con usuario/puerto propios (hoy se
  toma el primer salto y se avisa).
- Importar con «Reemplazar» también para grupos existentes.
- SFTP: rutas relativas escritas a mano en el campo de ruta (resolverlas a
  absolutas antes de navegar).
- Snippets en la terminal: descartar respuestas de render obsoletas.
- Uptime de 7 y 30 días ponderado por tiempo (hoy se calcula por número de
  checks, que es una aproximación cuando el intervalo cambia).

## Tareas no técnicas

- Generar y respaldar offline la llave de firma del updater.
