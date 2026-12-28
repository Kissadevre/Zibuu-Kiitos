# Roadmap

Cada hito se publica primero como una o varias betas (`development`) y luego
como estable (`main`). Las fechas no están fijadas.

## Fase 0: cimientos (sin release)

Objetivo: validar las piezas de riesgo y dejar la cadena completa funcionando.

Spikes (cada uno con conclusión escrita en un ADR):

1. `russh`: shell con PTY, jump host, port forwarding local/remoto/dinámico y
   agente SSH en los tres sistemas (incluido Pageant y el named pipe en
   Windows).
2. xterm.js en WebKitGTK: rendimiento con salida masiva (`cat` de un archivo
   grande, `htop`) y respaldo del renderer.
3. IPC: `Channel` para la terminal y generación de tipos TS (`specta`).
4. Ping sin privilegios en Linux, macOS y Windows.
5. Updater con canales beta/estable y el formato de versión.
6. Formatos de llaves: importación PEM y `.ppk`.

Entregables: workspace con toolchain fijado (`rust-toolchain.toml`, `.nvmrc`,
`packageManager`), icono provisional, app Tauri vacía con navegación, i18n y tema; bóveda
mínima; CI en los tres sistemas; workflow de release probado con una beta
interna; `xtask release`.

## 0.1: bóveda, hosts y terminal

- Bóveda completa (crear, desbloquear, recordar, auto-bloqueo, cambiar
  contraseña).
- Hosts, grupos, tags, identidades, jump hosts.
- Importar/exportar: JSON (hosts, grupos, identidades, tags, port forwards),
  `~/.ssh/config` y CSV; `known_hosts`.
- Terminal SSH completa: pestañas, paneles divididos, broadcast, reconexión,
  host keys, port forwarding, terminal local, perfiles y temas.
- Autenticación con contraseña y con llave importada (la gestión completa de
  llaves llega en 0.2).
- Bandeja, actualizaciones, "Acerca de" con versión completa.

Criterio de aceptación: administrar servidores reales a diario solo con Kiitos
para la terminal en Ubuntu y macOS.

## 0.2: llaves y agente

Generar, importar, exportar y desplegar llaves; agente SSH del sistema; agent
forwarding.

## 0.3: SFTP

Dos paneles, local↔remoto y remoto↔remoto, cola, reanudación, conflictos,
permisos, favoritos.

## 0.4: monitoreo

Todos los tipos de check, historial con huecos, uptime, alertas nativas,
webhook y Telegram, mantenimiento, indicador en bandeja.

## 0.5: Zabbix

Varios servidores, problemas, acknowledge, vinculación con hosts, métricas y
gráficas.

## 0.6: automatizaciones

Snippets, flujos de pasos, ejecución multi-host, simulación, programación con
política de ejecuciones perdidas, historial.

## 1.0: pulido

Accesibilidad, rendimiento con cientos de hosts, inglés (si se decide), prueba
manual en Windows, documentación de usuario completa, revisión de seguridad de
la bóveda.

## 1.1: respaldo, editor, Docker, sistema y Minecraft

Plan completo en [PLAN-1.1](PLAN-1.1.md). Una beta por función, en este
orden: respaldo cifrado, editor de archivos remotos, panel de Docker,
servicios y logs, consola RCON. La estable 1.1.0 sale con las cinco probadas.

## 1.3: idiomas, panel del servidor y restaurar la sesión

Plan completo en [PLAN-1.3](PLAN-1.3.md). Una beta por función, después de la
1.2.0 estable.

## Más adelante (ideas)

Sincronización de carpetas, grabación de sesiones, ProxyJump con varios
saltos, disparar automatizaciones desde eventos de monitoreo, línea de tiempo
unificada de Zabbix y monitoreo, firma de código, ARM64, daemon opcional.
