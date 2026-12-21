# Mockups de Kiitos

Once propuestas de interfaz generadas con IA mediante la herramienta integrada `image_gen.imagegen`: ocho pantallas oscuras y tres claras. Son referencias visuales estáticas; la implementación sigue [docs/UI.md](../UI.md), que prevalece para colores, tipografía, medidas, accesibilidad y comportamiento.

Toda la información es ficticia: dominios bajo `example.com`, direcciones privadas o de documentación, cuenta genérica `operador` y huellas abreviadas marcadas como ejemplo. No contienen secretos ni llaves reales.

## Índice

| Imagen | Tema | Tamaño real | Contenido |
|---|---|---|---|
| [01-desbloqueo-dark.png](01-desbloqueo-dark.png) | Oscuro | 1536 × 1024 | Contraseña maestra, recordar equipo y estado de bóveda bloqueada. |
| [02-hosts-dark.png](02-hosts-dark.png) | Oscuro | 1536 × 1024 | Grupos, hosts, distribuciones, estados y detalle con Terminal, SFTP, monitores y Zabbix. |
| [02-hosts-light.png](02-hosts-light.png) | Claro | 1536 × 1024 | La misma vista de hosts con superficies claras y texto azul marino. |
| [03-terminal-dark.png](03-terminal-dark.png) | Oscuro | 1586 × 992 | Tres paneles SSH, broadcast violeta en dos paneles y túnel activo. |
| [04-sftp-dark.png](04-sftp-dark.png) | Oscuro | 1585 × 992 | Exploradores local/remoto, permisos, tamaños y cola con progreso y velocidad. |
| [05-monitoreo-dark.png](05-monitoreo-dark.png) | Oscuro | 1536 × 1024 | Checks HTTP, ping, DNS, TLS y TCP; historial, huecos sin datos, latencia, disponibilidad y cobertura. |
| [05-monitoreo-light.png](05-monitoreo-light.png) | Claro | 1536 × 1024 | Monitoreo en claro con las mismas distinciones de estado y observación. |
| [06-zabbix-dark.png](06-zabbix-dark.png) | Oscuro | 1536 × 1024 | Problemas de dos servidores, severidades, reconocimiento y gráfica CPU/carga con dos ejes. |
| [06-zabbix-light.png](06-zabbix-light.png) | Claro | 1536 × 1024 | Problemas y métricas de Zabbix sobre superficies claras. |
| [07-automatizaciones-dark.png](07-automatizaciones-dark.png) | Oscuro | 1536 × 1024 | Editor de pasos, destinos por grupo/tag, cron y ejecución con salida por host. |
| [08-llaves-dark.png](08-llaves-dark.png) | Oscuro | 1536 × 1024 | Bóveda Ed25519/RSA/ECDSA, huellas de ejemplo, hosts vinculados y agente del sistema. |

Se solicitó un lienzo de 1536 × 960 (16:10) en los prompts. La herramienta no ofrece un parámetro de tamaño y entregó los tamaños indicados; 1536 × 1024 es el tamaño nativo cercano previsto en el handoff. Se conservaron los PNG originales sin recortar, reescalar ni retocar mediante herramientas externas.

## Generación y revisión

Los [prompts y parámetros completos](PROMPTS.md) incluyen las once generaciones iniciales y tres correcciones con la misma herramienta: retirar sincronización de SFTP y precisar disponibilidad/cobertura en las dos variantes de Monitoreo. Cada PNG final fue abierto con `view_image`; las tres versiones corregidas también se revisaron después de sustituir sus primeras versiones.

Las pantallas comparten barra de título nativa, columna de módulos, lateral contextual, pestañas y barra de estado. En desbloqueo se muestra el estado bloqueado y el monitoreo en pausa. Los estados combinan color e icono; los huecos sin observación son grises, y broadcast usa violeta.

## Artefactos de texto conocidos y límites

- El rótulo largo «Automatizaciones» queda pequeño en la columna de módulos; en Zabbix claro aparece partido en dos líneas con guion.
- En Terminal, algunos fragmentos pequeños de comandos, opciones, columnas y logs presentan espaciado o sintaxis aproximados. Son salida ilustrativa; no deben copiarse como comandos ejecutables.
- Las huellas `SHA256:DEMO…` son marcadores ficticios abreviados, no huellas válidas ni material criptográfico utilizable.
- Los glifos de iconos, logos de distribuciones, controles nativos, grosores y espaciados varían ligeramente entre generaciones. Algunos botones o badges tienen un sombreado suave añadido por el generador.
- Las fuentes Nunito Sans y JetBrains Mono, los hexadecimales y los radios 8/12 px se especificaron en los prompts; un bitmap generado no acredita su reproducción exacta ni el cumplimiento de contraste WCAG. Para implementar se deben usar los tokens y fuentes reales de [UI.md](../UI.md).
- Porcentajes, tiempos, velocidades y gráficas son datos ilustrativos independientes, no una serie de telemetría validada. La disponibilidad se calcula sobre tiempo observado; la cobertura expresa qué parte del periodo se observó.

Los rótulos principales y las acciones de cada pantalla son legibles. Estos artefactos menores quedan registrados para que la implementación use texto y componentes reales.

