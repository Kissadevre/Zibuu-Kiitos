# Visión y alcance

## Qué es Kiitos

Kiitos es una aplicación de escritorio para administrar servidores. Junta en un
solo lugar lo que hoy se reparte entre un cliente SSH (al estilo Termius), un
cliente SFTP, una herramienta de automatización, un monitor de disponibilidad
(al estilo Uptime Kuma) y el panel de Zabbix.

## Para quién

Administradores de sistemas y desarrolladores que gestionan desde unos pocos
hasta algunos cientos de servidores y quieren una sola herramienta, local y sin
cuenta en la nube. El proyecto es público y open source (`MIT OR Apache-2.0`).

## Principios

1. **Local primero.** Todo vive en el equipo del usuario. No hay servidor
   propio, cuenta ni sincronización. Lo único que sale a internet por cuenta
   propia es la consulta de actualizaciones.
2. **Los secretos no salen de Rust.** Llaves privadas, contraseñas y tokens se
   descifran solo en el backend y nunca llegan a la interfaz web
   ([seguridad](SEGURIDAD.md)).
3. **Funciona mientras está abierta.** El monitoreo y las automatizaciones
   programadas corren dentro de la app (también minimizada en la bandeja). No
   hay daemon ([ADR 0002](adr/0002-sin-daemon.md)).
4. **Multiplataforma de verdad.** Windows 11, macOS 13+ y Ubuntu 24.04+ son
   ciudadanos de primera ([multiplataforma](MULTIPLATAFORMA.md)).
5. **Tus datos son tuyos.** La configuración se exporta en JSON, siempre sin
   secretos, y un respaldo cifrado guarda todo, secretos incluidos.

## Módulos

| Módulo | Resumen | Especificación |
|---|---|---|
| Hosts | Servidores, grupos, tags, identidades, jump hosts | [hosts](modulos/hosts.md) |
| Terminal | SSH con pestañas, paneles, broadcast, port forwarding, terminal local | [terminal](modulos/terminal.md) |
| Llaves | Bóveda de llaves SSH, generación, despliegue, agente del sistema | [llaves](modulos/llaves.md) |
| SFTP | Transferencias local↔remoto y remoto↔remoto | [sftp](modulos/sftp.md) |
| Monitoreo | Checks de disponibilidad, historial y alertas | [monitoreo](modulos/monitoreo.md) |
| Zabbix | Problemas, métricas y gráficas de Zabbix 7.0+ | [zabbix](modulos/zabbix.md) |
| Automatizaciones | Flujos de pasos y scripts en varios hosts | [automatizaciones](modulos/automatizaciones.md) |
| Editor | Archivos remotos, con copia `.bak`, sudo y validación | [editor](modulos/editor.md) |
| Docker | Contenedores y proyectos Compose de un host | [docker](modulos/docker.md) |
| Sistema | Resumen del servidor, servicios de systemd y logs | [sistema](modulos/sistema.md) |
| Minecraft | Consola RCON para servidores Paper | [minecraft](modulos/minecraft.md) |
| Escritorios | VNC y mosaicos | [escritorios](modulos/escritorios.md) |
| Respaldo | Archivo cifrado con todo, secretos incluidos | [respaldo](modulos/respaldo.md) |
| Importar/exportar | JSON propio, `~/.ssh/config` y CSV | [importar-exportar](modulos/importar-exportar.md) |
| Aplicación | Bóveda, bandeja, ajustes, actualizaciones, idioma | [aplicacion](modulos/aplicacion.md) |

## Fuera de alcance

- Daemon o servicio que monitoree con la app cerrada
  ([ADR 0002](adr/0002-sin-daemon.md)).
- Sincronización entre dispositivos o cuentas en la nube.
- Versión web o móvil.
- Equipos con permisos compartidos (Kiitos es de un solo usuario por equipo).
- Llaves FIDO2 (`ed25519-sk`, `ecdsa-sk`).
- Importar desde Termius, PuTTY o MobaXterm.
- Lenguaje de scripting embebido (Rhai, Lua) en las automatizaciones.
