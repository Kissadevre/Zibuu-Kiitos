# Changelog

Formato de versiones en [RELEASES](RELEASES.md).

## Sin versión (2026-12-21)

- Primera implementación de Kiitos (fases 0 a 0.6 del backend):
  - bóveda con Argon2id + XChaCha20-Poly1305, desbloqueo, «recordar en este
    equipo», auto-bloqueo y cambio de contraseña maestra;
  - hosts, grupos con herencia, identidades, tags, jump hosts, túneles
    local/remoto/SOCKS5 y llaves de host conocidas (confiar al primer uso);
  - terminal SSH y local (paneles, broadcast), llaves SSH (generar, importar,
    exportar, desplegar) y agente del sistema;
  - importar/exportar JSON sin secretos, `~/.ssh/config`, CSV y
    `known_hosts`;
  - SFTP local↔remoto y remoto↔remoto con cola, pausa, conflictos y
    reanudación;
  - monitoreo (ping, TCP, HTTP, DNS, TLS, comando SSH, UDP, SNMP v2c, bases de
    datos), uptime sobre tiempo observado, alertas nativas, webhook y Telegram;
  - cliente de Zabbix 7.0+ (problemas, reconocimiento, métricas, vinculación);
  - automatizaciones con pasos, variables, simulación y cron con ejecuciones
    perdidas; actualizaciones con canales beta y estable.
- Interfaz de 0.1 y 0.2: bóveda, hosts, terminal, prompts, túneles, llaves,
  importar/exportar y ajustes, con modo simulado para pruebas en navegador.
- CI en Linux, macOS y Windows, auditoría diaria, workflow de release y
  `cargo xtask release`. ADRs 0006 a 0008, guía de uso y guía de desarrollo.

- Documentación de planificación: visión, arquitectura, modelo de datos,
  seguridad, multiplataforma, calidad, releases, roadmap, pendientes,
  especificación de los nueve módulos y ADRs 0001 a 0005.
- Guía de interfaz (`docs/UI.md`): paleta de Zibuu con estados saturados y
  contraste AA, Nunito Sans + JetBrains Mono, radio 8/12 px, barra de título
  nativa, estructura de la ventana y mantenimiento por tokens.
- Decisiones previas al desarrollo: logo provisional, comunidad cerrada hasta
  la 1.0 y toolchain fijado (Rust 1.99, Node 24, pnpm con corepack).
- `SECURITY.md` con el contacto para reportar vulnerabilidades.
- Once mockups generados con IA en `docs/mockups/` (ocho pantallas oscuras y
  tres claras) con sus prompts.
- README en inglés y español, licencia `MIT OR Apache-2.0` y `.gitignore`.
