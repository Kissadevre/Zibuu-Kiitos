# Plan de la versión 1.3

Tres funciones decididas el 2026-12-27, más tres mejoras pedidas el
2026-12-28. Cada bloque sale como beta propia
(`1.3.0-beta.N`); la estable 1.3.0 sale cuando todo está probado y el dueño
da el visto bueno.

| Orden | Función | Beta | Dónde |
|---|---|---|---|
| 1 | [Mejoras rápidas](#mejoras-rápidas) | 1.3.0-beta.1 | Acerca de, Zabbix y pestañas |
| 2 | [Idiomas](#1-idiomas) | 1.3.0-beta.2 | Ajustes → Apariencia y primer arranque |
| 3 | [Panel del servidor](#2-panel-del-servidor) | 1.3.0-beta.3 | Sistema → Resumen |
| 4 | [Restaurar la sesión](#3-restaurar-la-sesión) | 1.3.0-beta.4 | Al abrir la app |

Los idiomas van antes para que el panel y la sesión nazcan ya traducidos.

## Mejoras rápidas

- **Acerca de:** Kiitos es un producto de Zibuu Studios, con enlace a
  <https://zibuu.net/>.
- **Zabbix:** reconocer y cerrar varios problemas a la vez
  ([zabbix](modulos/zabbix.md#funciones)).
- **Pestañas:** cerrar la activa con `Ctrl W` o `⌘ W`
  ([atajos](modulos/aplicacion.md#navegación)).

## 1. Idiomas

**Qué resuelve:** el proyecto es público y la app solo está en español.

**Archivos:** una carpeta por idioma y un JSON por módulo.

```text
app/src/locales/
  es/  app.json  hosts.json  docker.json  errors.json  native.json …
  en/  (los mismos archivos)
```

- **Disponibles:** español (referencia) e inglés. Van incluidos en la app; no
  se cargan archivos externos.
- **Añadir un idioma** es crear su carpeta con los mismos archivos. Ajustes lo
  muestra solo, con su nombre propio («Español», «English»), definido en
  `app.json`.
- **Primer arranque:** la primera pantalla deja elegir el idioma antes de crear
  la contraseña maestra.
- **Elección:** «Automático (idioma del sistema)» o uno concreto. Cambia al
  momento, sin reiniciar. Las instalaciones nuevas empiezan en automático; las
  que ya existen siguen en español. Si el sistema usa un idioma que no
  tenemos, se usa inglés.
- **Texto que falte:** se muestra en español, nunca la clave.
- **Peso:** solo se carga el idioma en uso y el de respaldo.
- **Fechas, números y componentes de PrimeVue** siguen el idioma elegido (hoy
  las fechas y los porcentajes están fijados en español).

**Textos que hoy escribe Rust en español:**

- Bandeja, notificaciones y mensajes de alerta: salen de `native.json`, el
  mismo archivo que usa la interfaz, incluido al compilar.
- Informe de importar: Rust devuelve código y datos, y la interfaz pone el
  texto.
- El detalle técnico de los errores no se traduce; su mensaje principal sí.
- No se traduce lo que viene de fuera: salida de comandos, logs, nombres ni
  problemas de Zabbix.

**Pruebas:** todos los idiomas tienen las mismas claves y los mismos
parámetros; no queda texto visible fuera de los archivos; las pantallas no se
desbordan en inglés. La traducción la hace Claude y conviene que la revise una
persona.

## 2. Panel del servidor

**Qué resuelve:** saber cómo está un servidor al entrar, sin abrir una terminal.

**Dónde:** Sistema pasa a tener **Resumen**, Servicios y Logs. El detalle del
host muestra CPU, memoria y disco en pequeño, con acceso al resumen completo.

| Bloque | Datos |
|---|---|
| Sistema | Distribución, kernel, arquitectura, tiempo encendido, si pide reinicio |
| CPU | Uso total y por núcleo, carga media |
| Memoria | Usada, disponible y swap |
| Discos | Espacio e inodos por punto de montaje, con aviso al 80 % y al 90 % |
| Red | Tráfico de entrada y salida por interfaz |
| Procesos | Los que más CPU y memoria usan |

- **Sin instalar nada:** un solo comando por lectura, sin sudo, a través de la
  conexión SSH que ya existe. Los datos salen de `/proc`, `df` y `ps`.
- **Consumo:** consulta cada 5 s (ajustable entre 2 y 60) y solo mientras el
  resumen se ve. Al ocultarlo o desactivar el módulo Sistema, se detiene. En
  el detalle del host se lee una vez, con botón de actualizar, y solo si ya
  hay conexión: abrir el detalle nunca inicia una.
- **Gráficas:** CPU, memoria y red de los últimos 10 minutos, en memoria. No se
  guarda historial; para eso están Monitoreo y Zabbix.
- **Compatibilidad:** Linux con glibc o BusyBox. Lo que un servidor no ofrezca
  se muestra como «No disponible», sin fallar el resto. macOS, BSD y Windows
  muestran un aviso.
- **Solo lectura:** terminar procesos queda fuera de la 1.3.

**Pruebas:** lectores con salidas reales de Debian, Ubuntu, Alpine y RHEL;
integración con el servidor OpenSSH de Docker; ninguna consulta con el panel
oculto.

## 3. Restaurar la sesión

**Qué resuelve:** al reabrir Kiitos hay que volver a abrir todo a mano.

**Cómo funciona:**

1. Kiitos guarda las pestañas y los paneles cada vez que cambian.
2. Al abrir la app y desbloquear la bóveda, un aviso pregunta **Restaurar** o
   **Empezar de cero**, con el número de pestañas y servidores. Si no había
   nada, no pregunta.
3. Al restaurar vuelven las pestañas en su orden. Cada terminal se conecta al
   entrar en su pestaña, para no abrir decenas de conexiones de golpe.

- **Vuelven:** módulos, hosts, terminales con sus divisiones, archivos del
  editor y escritorios.
- **No vuelven:** el contenido de la terminal, los programas que corrían en
  ella, el broadcast ni los cambios sin guardar del editor.
- **Espacios guardados:** la disposición actual se puede guardar con nombre
  («Producción») y abrir después desde la paleta de comandos o la barra
  lateral. Abrir uno añade sus pestañas; no cierra las que haya.
- **Hosts borrados o módulos desactivados:** esas pestañas se omiten y se avisa.
- **Datos:** solo identificadores, rutas y disposición; nunca comandos, salida
  ni secretos. La última sesión se queda en el equipo. Los espacios guardados
  entran en el respaldo cifrado.

**Pruebas:** guardar y restaurar con divisiones anidadas, hosts borrados y
módulos apagados; cierre inesperado de la app; comprobación en la app
compilada.

## Fuera de la 1.3

Actualizaciones del sistema, automatizaciones disparadas por alertas, respaldo
automático, sincronizar carpetas y explorador de bases de datos. Quedan como
candidatas para versiones siguientes.
