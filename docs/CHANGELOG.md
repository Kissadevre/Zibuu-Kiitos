# Changelog

Formato de versiones en [RELEASES](RELEASES.md).

## Sin versión (2026-12-29)

- Releases: cada estable lleva también su changelog en Zibuu
  ([releases](RELEASES.md#changelog-en-zibuu)).
- Documentación al día con la 1.3.2:
  - corregido lo que no coincidía con la app: ping en Windows, bandeja, SNMP v3,
    perfiles de terminal, sudo en automatizaciones, comprobación de
    actualizaciones, modelo de datos y lo que prueba CI;
  - el índice, la visión y los README incluyen todos los módulos;
  - sin daemon: se valoró de nuevo y sigue descartado
    ([ADR 0002](adr/0002-sin-daemon.md));
  - retirados los planes de la 1.1 y la 1.3, ya publicados, y los mockups,
    anteriores al rediseño de la 1.2. Siguen en el historial de Git.

## 26W53L-1.3.2 (2026-12-29)

Reúne la beta 1.3.2-beta.1:

- Sistema → Resumen: el selector «Intervalo» queda alineado con los botones
  «Pausar» y «Actualizar resumen».

Límites conocidos en [PENDIENTES](PENDIENTES.md).

## 26W53K-1.3.2-beta.1 (2026-12-29)

- Sistema → Resumen: el selector «Intervalo» queda alineado con los botones
  «Pausar» y «Actualizar resumen».

## 26W53J-1.3.1 (2026-12-28)

Reúne la beta 1.3.1-beta.1:

- Arreglo: los enlaces web, el de «Acerca de» y los de la terminal, ya abren el
  navegador.
- Arreglo: «Copiar diagnóstico» y copiar al seleccionar en la terminal usan el
  portapapeles del sistema y ya no dan error.
- Ajustes → General → Debug: registra más detalle en los logs, sin contraseñas ni
  llaves, para averiguar por qué falla algo. En «Acerca de», «Guardar
  diagnóstico…» guarda los logs de los últimos 3 días en un archivo
  ([aplicación](modulos/aplicacion.md#diagnóstico)).

Límites conocidos en [PENDIENTES](PENDIENTES.md).

## 26W53I-1.3.1-beta.1 (2026-12-28)

- Arreglo: los enlaces web, el de «Acerca de» y los de la terminal, ya abren el
  navegador.
- Arreglo: «Copiar diagnóstico» y copiar al seleccionar en la terminal usan el
  portapapeles del sistema y ya no dependen del permiso de la ventana.
- Ajustes → General → Debug: registra más detalle en los logs, sin contraseñas ni
  llaves, para averiguar por qué falla algo. En «Acerca de», «Guardar
  diagnóstico…» guarda los logs de los últimos 3 días en un archivo. Ver
  [Aplicación](modulos/aplicacion.md#diagnóstico).

## 26W53H-1.3.0 (2026-12-28)

Reúne las betas 1.3.0-beta.1 a beta.5:

- Idiomas: Kiitos también en inglés, elegible en el primer arranque y en
  Ajustes → Apariencia ([idiomas](IDIOMAS.md)).
- Sistema → Resumen: CPU, memoria, discos, red y procesos de un servidor Linux,
  sin instalar nada en él ([sistema](modulos/sistema.md#resumen)).
- Restaurar la sesión: al abrir Kiitos se recuperan las pestañas de la última
  vez, y se pueden guardar grupos de pestañas con nombre
  ([aplicación](modulos/aplicacion.md#sesión-y-espacios-guardados)).
- Zabbix: reconocer y cerrar varios problemas a la vez
  ([zabbix](modulos/zabbix.md#funciones)).
- Pestañas: `Ctrl W` (`⌘ W` en macOS) cierra la activa; dentro de una terminal, en
  Linux y Windows es `Ctrl Mayús W`.
- Acerca de: Kiitos es un producto de Zibuu Studios.
- Arreglos:
  - Los diálogos ya no quitan el foco al botón que se esté usando al abrirse.
  - El botón «Desbloquear» queda separado del campo de la contraseña.

Fallos conocidos, que se corrigen en la 1.3.1: no se abren los enlaces web (el de
«Acerca de» y los de la terminal) y «Copiar diagnóstico» puede dar error. Otros
límites en [PENDIENTES](PENDIENTES.md).

## 26W53G-1.3.0-beta.5 (2026-12-28)

- Bóveda: el botón «Desbloquear» ya no queda pegado al campo de la contraseña en
  los equipos sin llavero del sistema.

## 26W53F-1.3.0-beta.4 (2026-12-28)

- Restaurar la sesión: al abrir Kiitos se pueden recuperar las pestañas de la
  última vez, y guardar grupos de pestañas con nombre. Ver
  [Aplicación](modulos/aplicacion.md#sesión-y-espacios-guardados).

## 26W53E-1.3.0-beta.3 (2026-12-28)

- Sistema: nueva pestaña Resumen con CPU, memoria, discos, red y procesos del
  servidor, sin instalar nada en él. El detalle del host muestra lo principal.
  Ver [Sistema](modulos/sistema.md#resumen).
- Diálogos: al abrirse ya no quitan el foco al botón que se esté usando.

## 26W53D-1.3.0-beta.2 (2026-12-28)

- Idiomas: Kiitos también en inglés. Se elige en el primer arranque y en
  Ajustes → Apariencia, y cambia sin reiniciar. Las instalaciones nuevas usan el
  idioma del sistema; las que ya existen siguen en español. Ver
  [Idiomas](IDIOMAS.md).

## 26W53C-1.3.0-beta.1 (2026-12-28)

- Zabbix: reconocer y cerrar varios problemas a la vez, con casillas, mensaje
  común y el motivo de los que Zabbix no deja cerrar. Ver
  [Zabbix](modulos/zabbix.md#funciones).
- Pestañas: `Ctrl W` (`⌘ W` en macOS) cierra la activa. Dentro de una terminal o
  un escritorio remoto, en Linux y Windows es `Ctrl Mayús W`. En macOS, `⌘ W` ya
  no oculta la ventana. Ver [Aplicación](modulos/aplicacion.md#navegación).
- Acerca de: Kiitos es un producto de Zibuu Studios, con enlace a zibuu.net.

## 26W53B-1.2.0 (2026-12-28)

Reúne las betas 1.2.0-beta.1 a beta.7:

- Interfaz rediseñada: una sola escala de letra y espacios, mejor contraste,
  barras laterales con contenido útil, Ajustes a todo el ancho y pantallas
  vacías con la acción para empezar ([UI](UI.md)).
- Identidad definitiva: icono de la app, de los instaladores y de la bandeja,
  símbolo y logotipo ([marca](marca/README.md)).
- Ajustes → Módulos: activa solo lo que usas; un módulo desactivado no trabaja
  en segundo plano ([aplicación](modulos/aplicacion.md#módulos-activos)).
- Exportar: se eligen las secciones y se añaden Escritorios y Servidores de
  Minecraft ([importar y exportar](modulos/importar-exportar.md)).
- Arreglos:
  - Una automatización interrumpida al cerrar Kiitos ya no queda «en ejecución».
  - Escribir mientras se abre un diálogo ya no lleva el texto al primer campo.
  - Los botones que están trabajando no aceptan una segunda pulsación.
  - El botón de nueva terminal queda siempre a la vista.
- Seguridad: zbus 5.19.1 y 6.9.0 (RUSTSEC-2026-0724) y field-offset 0.3.8.

Límites conocidos en [PENDIENTES](PENDIENTES.md).

## 26W53A-1.2.0-beta.7 (2026-12-28)

- Hosts: el número de hosts de cada grupo queda alineado con el de Favoritos y
  el resto de la barra lateral. El lápiz para editar el grupo aparece en su
  lugar al pasar el ratón o con el teclado.
- Ajustes: «Importar y exportar» ya no lleva icono, como las demás secciones.
- Arreglo: si se escribía en un campo mientras un diálogo terminaba de abrirse,
  el texto podía acabar en el primer campo.
- Seguridad: zbus 5.19.1 y 6.9.0 (RUSTSEC-2026-0724: en Linux, un mensaje de
  D-Bus podía cortar la conexión de Kiitos con el escritorio) y field-offset
  0.3.8 (la versión anterior fue retirada).
- Documentación: plan de la 1.3 (idiomas, panel del servidor y
  restaurar la sesión).

## 26W52P-1.2.0-beta.6 (2026-12-25)

- Ajustes → Módulos: activa solo lo que usas. Un módulo desactivado desaparece de
  la interfaz y deja de trabajar en segundo plano, sin perder sus datos. Ver
  [Aplicación](modulos/aplicacion.md#módulos-activos).
- Exportar: se añaden Escritorios (con sus mosaicos) y Servidores de Minecraft, y
  es más fácil elegir solo una parte. Ver
  [Importar y exportar](modulos/importar-exportar.md).
- Arreglo: una automatización interrumpida al cerrar Kiitos ya no queda «en
  ejecución» para siempre en el historial; pasa a cancelada.

## 26W52O-1.2.0-beta.5 (2026-12-23)

- Identidad definitiva de Kiitos: icono de la app y de los instaladores, icono de
  la bandeja (en macOS se adapta a la barra de menús), y símbolo y logotipo
  dentro de la app en lugar de la «K» provisional. Los README llevan la nueva
  cabecera. Ver [Identidad de marca](marca/README.md).

## 26W52N-1.2.0-beta.4 (2026-12-23)

- Interfaz (rediseño 1.2.0, entrega 4). Ver [UI](UI.md):
  - Hosts: «Terminal» es la acción principal del detalle y las demás caben en una
    fila.
  - Monitoreo: el resumen incluye todos los estados y la tabla y el detalle se
    ven completos. La barra de estado avisa en rojo si algo está caído.
  - Docker: cada contenedor ocupa una fila y solo ofrece las acciones válidas
    para su estado.
  - Escritorios, SFTP, Llaves, Identidades y Hosts conocidos: menos espacio
    perdido y sin datos repetidos.
  - Pantallas vacías con un mismo diseño y la acción para empezar.
  - Textos: singular y plural correctos, y botones que dicen qué hacen («Crear»,
    «Generar», «Guardar»).
  - Al abrir un diálogo, el foco empieza en el primer campo.

## 26W52M-1.2.0-beta.3 (2026-12-23)

- Interfaz (rediseño 1.2.0, entrega 3): las barras laterales muestran siempre
  contenido útil, sin selectores repetidos dentro de la vista, y cada pestaña
  lleva el icono de su módulo. Ver [UI](UI.md).
- Ajustes usa todo el ancho: las secciones pasan a la barra lateral y el
  contenido se reparte en dos bloques.
- Automatizaciones: los flujos se eligen en la barra lateral, y cambiar de flujo
  con cambios sin guardar pide confirmación.
- El atajo de búsqueda se muestra como `Ctrl K` en Linux y Windows.
- Arreglo: el botón de nueva terminal ya no queda fuera de la ventana con muchas
  pestañas abiertas.

## 26W52L-1.2.0-beta.2 (2026-12-23)

- Interfaz (rediseño 1.2.0, entrega 2): una sola escala de letra y de espacios,
  pesos coherentes, mejor contraste, un único estilo de selección y áreas de
  pulsación más grandes. Ver [UI](UI.md).
- Desplegables, casillas y campos numéricos con aspecto propio: en Linux salían
  grises, más altos que el resto, y las casillas parecían rellenas.
- Los títulos de las vistas ya no llevan icono. En la columna de módulos,
  Automatizaciones se abrevia como «Flujos» y todos los módulos caben sin
  desplazarse.

## 26W52K-1.2.0-beta.1 (2026-12-23)

- Interfaz (rediseño 1.2.0, entrega 1): los botones recuperan su tamaño (36 px,
  texto de 13 px), la X de los diálogos deja de parecer la acción principal, el
  pie de los diálogos recupera su espacio y los avisos salen abajo a la
  izquierda, sin tapar «Guardar». Ver [UI](UI.md).
- Arreglo: los botones que están trabajando muestran un indicador y ya no
  aceptan una segunda pulsación.
- CI: los avisos «sin mantenimiento» de zvariant, zvariant_derive,
  zbus_names y chrono quedan aceptados hasta el 2027-01-22 en
  `osv-scanner.toml` (decisión del responsable; sin vulnerabilidad ni
  versión corregida). Ver [PENDIENTES](PENDIENTES.md).

## 26W52J-1.1.0 (2026-12-23)

Reúne las betas 1.0.1-beta.1 y 1.1.0-beta.1 a beta.6:

- Respaldo cifrado de la bóveda (`.kiitosbak`): crear, restaurar
  reemplazando o combinando ([respaldo](modulos/respaldo.md)).
- Editor de archivos remotos: detección de cambios externos, copia `.bak`,
  sudo y validación ([editor](modulos/editor.md)).
- Acciones en servidores: sudo con contraseña en la bóveda, registro de
  acciones y logs en vivo ([acciones](modulos/acciones-servidor.md)).
- Panel de Docker: proyectos de Compose, CPU y RAM, iniciar, detener,
  reiniciar, `pull` + `up -d`, logs y shell ([docker](modulos/docker.md)).
- Módulo Sistema: servicios de systemd y logs de journal, archivos y Docker
  ([sistema](modulos/sistema.md)).
- Consola de Minecraft por RCON: túnel SSH o directa, historial,
  autocompletado, jugadores y TPS, y `latest.log` ([minecraft](modulos/minecraft.md)).
- Escritorios remotos por VNC y mosaicos con varios escritorios en vivo
  ([escritorios](modulos/escritorios.md)).
- Arreglos:
  - La terminal vacía y las gráficas que no cargaban en la app instalada.
  - Mensajes claros de Zabbix cuando el servidor web bloquea la API.
  - El llavero del sistema ya no puede congelar la app.
  - Permisos 0700/0600 en la carpeta de datos.
  - Borrar un grupo con sus hosts ya no deja contraseñas en la bóveda.

Límites conocidos en [PENDIENTES](PENDIENTES.md).

## 26W52I-1.1.0-beta.6 (2026-12-23)

- Escritorios remotos por VNC, con túnel SSH o conexión directa y
  contraseña en la bóveda: control con teclado y ratón, teclas especiales,
  portapapeles y capturas. Mosaicos guardados para ver varios escritorios
  en vivo a la vez ([escritorios](modulos/escritorios.md)).

## 26W52H-1.1.0-beta.5 (2026-12-22)

- Consola de Minecraft por RCON: servidores con túnel SSH o conexión directa,
  contraseña en la bóveda, historial, autocompletado con los comandos del
  servidor, jugadores y TPS, y `latest.log` en vivo ([minecraft](modulos/minecraft.md)).
- Borrar un grupo con sus hosts ya no deja en la bóveda las contraseñas de
  esos hosts (SSH, sudo y RCON).

## 26W52G-1.1.0-beta.4 (2026-12-22)

- Módulo Sistema: servicios de systemd (estado, iniciar, detener, reiniciar,
  recargar, habilitar y deshabilitar; confirmación escribiendo el nombre para
  las unidades críticas) y logs en vivo de journal, archivos y Docker, con
  archivos favoritos por host ([sistema](modulos/sistema.md)).

## 26W52F-1.1.0-beta.3 (2026-12-22)

- Panel de Docker: contenedores agrupados por proyecto de Compose, CPU y RAM,
  iniciar, detener y reiniciar, actualizar con `pull` + `up -d`, logs y shell
  en el contenedor ([docker](modulos/docker.md)).

## 26W52E-1.1.0-beta.2 (2026-12-22)

- Editor de archivos remotos: abrir desde SFTP, guardar con detección de
  cambios externos, copia `.bak`, sudo y validación ([editor](modulos/editor.md)).
- Bases para acciones en servidores: sudo con contraseña en la bóveda,
  registro de acciones y logs en vivo ([acciones](modulos/acciones-servidor.md)).

## 26W52D-1.1.0-beta.1 (2026-12-22)

- Respaldo cifrado de la bóveda (`.kiitosbak`): crear, restaurar
  reemplazando o combinando ([respaldo](modulos/respaldo.md)).
- La carpeta de datos queda en 0700 y la base en 0600 al arrancar.
- El llavero del sistema se consulta fuera de los hilos de la app y con un
  límite de 5 s: un servicio de secretos que no responde ya no congela Kiitos.
- Plan de la 1.1 con ADR 0009 (respaldo cifrado)
  y ADR 0010 (acciones en servidores).
- Zabbix: si el servidor web bloquea la API (por ejemplo un 403 de nginx en
  `api_jsonrpc.php`), Kiitos lo dice con claridad en lugar de pedir revisar la
  URL y la red; una URL que no es la API también tiene su propio mensaje.

## 26W52C-1.0.1-beta.1 (2026-12-22)

- Terminal y gráficas: en la app instalada (macOS, Linux y Windows) la
  pestaña de terminal quedaba vacía y las gráficas no cargaban. La opción
  `freezePrototype` de Tauri congelaba `Object.prototype` y xterm.js y ECharts
  fallaban al cargar; se desactivó y un test lo vigila.
- Terminal: el renderer WebGL de xterm.js queda solo para WebView2 (Windows);
  en WebKit (macOS y Linux) se usa el renderer DOM.

## 26W52B-1.0.0 (2026-12-21)

Primera versión estable. Reúne la beta 0.1.0-beta.1:

- Bóveda cifrada (Argon2id + XChaCha20-Poly1305) con bloqueo automático y
  llavero del sistema.
- Hosts, grupos con herencia, identidades, tags, jump hosts y túneles
  (local, remoto, SOCKS5); llaves de host con confianza al primer uso.
- Terminal SSH y local con pestañas, paneles, broadcast y snippets.
- Llaves SSH (generar, importar, exportar, desplegar) y agente del sistema.
- SFTP local↔remoto y remoto↔remoto con cola, conflictos y reanudación.
- Monitoreo (ping, TCP, HTTP, DNS, TLS, comando SSH, UDP, SNMP v2c, bases de
  datos) con uptime sobre tiempo observado y alertas nativas, webhook y
  Telegram.
- Zabbix 7.0+: problemas, reconocimiento, métricas y vínculos con hosts.
- Automatizaciones con pasos, simulación, ejecución en varios hosts y cron.
- Importar y exportar sin secretos; actualizaciones con canales estable y beta.

Límites conocidos en [PENDIENTES](PENDIENTES.md).

## 26W52A-0.1.0-beta.1 (2026-12-21)

- Pulido para la 1.0: ECharts se carga solo al abrir una gráfica (el bundle
  inicial pasa de 542 kB a 343 kB); los snippets descartan respuestas viejas;
  SFTP rechaza rutas relativas escritas a mano y usa el sistema operativo
  (no el texto de la ruta) para decidir el formato de rutas locales.
- Importar: «Reemplazar» también actualiza grupos existentes y los monitores
  se validan antes de contarse como creados.
- `KIITOS_DATA_DIR` también mueve los logs.

- Interfaz de SFTP (dos paneles, cola, conflictos, marcadores), monitoreo
  (panel, detalle con latencia y huecos, formulario de checks, canales),
  Zabbix (servidores, problemas, reconocimiento, métricas y vínculos),
  automatizaciones (editor de pasos, simulación, ejecución en vivo, historial),
  snippets en la terminal y actualizaciones desde Ajustes.
- Exportar e importar también monitores, snippets, automatizaciones y
  servidores Zabbix (sin secretos).
- Icono provisional (la «K» celeste).
- SFTP: rutas locales de Windows (unidades y UNC) en migas de pan y «Subir».
- Importar: las automatizaciones importadas respetan su programación, al
  reemplazar un monitor se conservan sus canales y la vista previa reconoce
  hosts nuevos del mismo archivo.
- ECharts 6.1.0 (corrige GHSA-fgmj-fm8m-jvvx, XSS moderado en 6.0.0).
- Correcciones de la revisión: conexiones del pool que cambian durante la
  autenticación, archivos de llave elegidos que se olvidan al bloquear o
  cancelar, errores remotos de SFTP que ya no se reportan como «no existe»,
  `ping` que termina al agotar el tiempo, duplicados en CSV, SNMP por IPv6,
  vista previa de túneles al reemplazar, orden estable de los bindings.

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
