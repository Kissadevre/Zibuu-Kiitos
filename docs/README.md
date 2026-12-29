# Documentación de Kiitos

Para usar la app, empieza por la
[guía de uso](USUARIO.md).

## Producto

- [Guía de uso](USUARIO.md)
- [Visión y alcance](VISION.md)
- [Roadmap](ROADMAP.md)
- [Pendientes](PENDIENTES.md)

## Diseño técnico

- [Arquitectura](ARQUITECTURA.md)
- [Modelo de datos](MODELO-DATOS.md)
- [Seguridad](SEGURIDAD.md)
- [Multiplataforma](MULTIPLATAFORMA.md)
- [Calidad: pruebas y CI](CALIDAD.md)
- [Versionado y releases](RELEASES.md)
- [Desarrollo](DESARROLLO.md)
- [Guía de interfaz (UI/UX)](UI.md)
- [Idiomas](IDIOMAS.md)
- [Identidad de marca](marca/README.md)

## Módulos

- [Hosts](modulos/hosts.md)
- [Terminal](modulos/terminal.md)
- [Llaves SSH](modulos/llaves.md)
- [SFTP](modulos/sftp.md)
- [Monitoreo](modulos/monitoreo.md)
- [Zabbix](modulos/zabbix.md)
- [Automatizaciones](modulos/automatizaciones.md)
- [Acciones en servidores: sudo, registro y logs](modulos/acciones-servidor.md)
- [Editor de archivos remotos](modulos/editor.md)
- [Docker](modulos/docker.md)
- [Sistema](modulos/sistema.md)
- [Minecraft](modulos/minecraft.md)
- [Escritorios](modulos/escritorios.md)
- [Importar y exportar](modulos/importar-exportar.md)
- [Respaldo](modulos/respaldo.md)
- [Aplicación](modulos/aplicacion.md)

## Decisiones de arquitectura (ADR)

- [0001: Tauri 2 + Vue 3](adr/0001-tauri-vue.md)
- [0002: Monitoreo y automatizaciones solo con la app abierta](adr/0002-sin-daemon.md)
- [0003: Bóveda con cifrado por secreto](adr/0003-boveda-cifrado-por-secreto.md)
- [0004: Versión con semana ISO, rama y commit](adr/0004-versionado.md)
- [0005: Proyecto público, licencia y distribución](adr/0005-proyecto-publico.md)
- [0006: Contrato IPC con tipos generados por ts-rs](adr/0006-contrato-ipc-ts-rs.md)
- [0007: Manifiestos del updater en una release fija](adr/0007-updater-manifiestos.md)
- [0008: `ring` como proveedor criptográfico y sin `chrono`](adr/0008-ring-y-sin-chrono.md)
- [0009: Respaldo cifrado con secretos](adr/0009-respaldo-cifrado.md)
- [0010: Acciones en servidores con sudo, confirmaciones y auditoría](adr/0010-acciones-en-servidores.md)
- [0011: Escritorios remotos con noVNC y autenticación en Rust](adr/0011-vnc.md)

## Historial

- [Changelog](CHANGELOG.md)
