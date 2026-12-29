# Roadmap

Cada función se publica primero como beta (`development`) y luego en una estable
(`main`). Las fechas no están fijadas. Lo que trajo cada versión está en el
[changelog](CHANGELOG.md).

## Publicado

| Versión | Contenido |
|---|---|
| 1.0 | Bóveda, hosts, terminal, llaves, SFTP, monitoreo, Zabbix y automatizaciones |
| 1.1 | Respaldo cifrado, editor de archivos remotos, Docker, servicios y logs, Minecraft y escritorios VNC |
| 1.2 | Interfaz rediseñada, identidad de marca y módulos activables |
| 1.3 | Inglés, resumen del servidor, restaurar la sesión y espacios guardados |

## Siguiente versión

Sin decidir.

## Ideas

Sin compromiso ni orden. Las decisiones abiertas están en
[PENDIENTES](PENDIENTES.md).

- **Servidores:** actualizaciones del sistema, terminar procesos y explorador de
  bases de datos.
- **Automatizaciones:** dispararlas desde alertas de monitoreo.
- **Archivos:** sincronizar y comparar carpetas.
- **Terminal:** grabar sesiones e importar `ProxyJump` con varios saltos.
- **Monitoreo:** línea de tiempo unificada con Zabbix.
- **Respaldo automático:** hoy es solo manual
  ([ADR 0009](adr/0009-respaldo-cifrado.md)).

Un daemon queda descartado ([ADR 0002](adr/0002-sin-daemon.md)).
