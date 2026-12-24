# Guía de interfaz (UI/UX)

Kiitos usa la identidad visual de Zibuu (zibuu.net) adaptada a una herramienta
de escritorio densa. Esta guía es la referencia para implementar pantallas y
componentes. Los mockups están en [mockups/](mockups/README.md).

## Principios

1. **Lo importante se ve de un vistazo.** Un servidor caído, una bóveda
   desbloqueada o un broadcast activo no pueden pasar desapercibidos.
2. **Densidad sin ruido.** Mucha información por pantalla, con jerarquía clara
   y pocos colores a la vez.
3. **Teclado primero.** Toda acción frecuente tiene atajo; paleta de comandos
   con `Ctrl/Cmd+K`.
4. **Consistencia por construcción.** Los colores y medidas salen de tokens;
   ningún componente escribe colores a mano.

## Colores

### Marca (de zibuu.net)

| Token | Claro | Oscuro | Uso |
|---|---|---|---|
| `primary` | `#5bcefa` | `#74d8ff` | Botón principal, selección, pestaña activa, foco, cursor |
| `secondary` | `#f5a9b8` | `#ffb5c8` | Favoritos y acentos puntuales |
| `accent` | `#a78bfa` | `#b9a5ff` | Modos especiales: broadcast activo, automatización en curso |
| `ink` | `#08143b` | `#f7f9ff` | Texto principal |
| `body` | `#ffffff` | `#080d22` | Fondo de la ventana |
| `surface` | `#f8fbff` | `#111831` | Paneles, barra lateral, tarjetas |

De `primary` y de la tinta azul marino se derivan escalas 50–950 (primario y
superficies) para el preset de PrimeVue.

### Logotipo dentro de la app

El componente `BrandLogo` muestra el símbolo (columna de módulos y pantalla de
carga) y el logotipo horizontal (bóveda y «Acerca de»), en su versión clara u
oscura según el tema de la app. El gradiente del logo es solo para la marca:
ningún botón, icono ni estado lo usa. Reglas y archivos en
[Identidad de marca](marca/README.md).

### Reglas de contraste (WCAG AA)

- El texto sobre `primary` va en `ink` oscuro `#08143b` (9.9:1), nunca en
  blanco (`#5bcefa` sobre blanco: 1.8:1).
- Enlaces y texto en celeste en modo claro: `#176585` (6.5:1 sobre blanco).
- Texto secundario: `#5b6584` en claro y `#a4aecb` en oscuro (`--muted`); en filas
  seleccionadas, `--muted-strong`. Siempre 4.5:1 o más.

### Estados

Dos niveles por estado: **saturado** para el punto de estado, barras de uptime y
gráficas; **pastel** (los de zibuu.net) para fondos de badges con texto en su
tinta.

| Estado | Saturado (oscuro / claro) | Pastel | Tinta | Icono |
|---|---|---|---|---|
| Arriba | `#22c55e` / `#16a34a` | `#a8e6cf` | `#205443` | círculo lleno |
| Degradado | `#f59e0b` / `#b45309` | `#ffe6a7` | `#614900` | triángulo |
| Caído | `#ef4444` / `#dc2626` | `#f5b6c2` | `#702d3d` | círculo con X |
| Pausado | `#8c94ad` / `#5b6584` | `#d8d3f2` | `#423d63` | pausa |
| Sin datos | rayado gris | — | — | guion |
| Información | `#74d8ff` / `#176585` | `#a7e3fa` | `#185269` | i |

Para texto se usan las tintas `--success-ink`, `--warning-ink` y `--danger-ink`
(4.5:1 como mínimo); el color saturado queda para puntos, barras e iconos.

El rojo de "caído" nunca se sustituye por el rosa de marca. Los estados siempre
llevan icono además del color.

### Severidades de Zabbix

Se mantienen los colores por defecto de Zabbix para que se reconozcan:
No clasificado `#97aab3`, Información `#7499ff`, Advertencia `#ffc859`,
Media `#ffa059`, Alta `#e97659`, Desastre `#e45959`.

### Terminal: tema "Zibuu Night"

Fondo `#080d22`, texto `#f7f9ff`, cursor `#74d8ff`, selección `primary` al
30 %. Los 16 colores ANSI se derivan de la paleta (azul = `primary`,
magenta = `accent`, rojo/verde/amarillo de los estados saturados). Se incluyen
también temas clásicos; el tema de la terminal es independiente del de la app.

## Tipografía

| Uso | Fuente | Tamaño base |
|---|---|---|
| Interfaz | **Nunito Sans** (la de zibuu.net), incluida en la app | 14 px; 13 px en controles y tablas |
| Terminal y código | **JetBrains Mono** (OFL), incluida en la app | 14 px, configurable |

Escala única (`--text-*` en `app/src/theme/variables.css`): 11, 12, 13, 14, 16,
18, 24 y 32 px. Los 11 px se reservan para las etiquetas de la columna de
módulos, los rótulos en mayúsculas y auxiliares secundarios.

Pesos: 400 texto; 600 botones, nombres, encabezados de tabla y subtítulos; 700
título de la vista y cifras destacadas.

## Forma y espaciado

- Radio: **8 px** en controles (botones, inputs, pestañas), **12 px** en
  tarjetas y diálogos, 24 px solo en pantallas de bienvenida y desbloqueo.
- Espaciado en múltiplos de 4 px (`--space-*`); se admiten ajustes ópticos de
  1 a 3 px. `app/tests/visual-system.test.ts` rechaza tamaños de letra y
  espacios fuera de la escala.
- Dos densidades seleccionables: compacta y cómoda. Cambian filas y listas, no
  el alto de los controles.
- Áreas de pulsación de al menos 24 × 24 px, también en iconos pequeños.
- Sombras suaves solo en elementos flotantes (menús, diálogos, toasts).

## Botones, diálogos y avisos

- Botones y campos: **36 px** de alto, texto de 13 px; variante compacta de
  32 px. Los secundarios usan `ink`, no el gris de texto secundario. Los de
  peligro llevan borde neutro y texto rojo; el fondo rojo aparece al pasar el
  puntero.
- **Desplegables, casillas y campos numéricos** tienen aspecto propio, porque
  cada motor (WebKitGTK, WebKit, WebView2) dibuja los nativos distinto. Todo
  `<select>` va dentro de `.select-control`.
- **Selección:** un solo estilo en columna de módulos, barra lateral y listas:
  fondo `--selected`, texto `--link`, peso 600.
- **Cargando:** el botón muestra un indicador, conserva su etiqueta y queda
  desactivado de forma nativa, para que la acción no se envíe dos veces. Al
  terminar recupera el foco si nadie lo movió. Lo resuelve `UiButton`: basta
  con pasar `loading`.
- **Diálogos:** la X es un botón de texto; el único botón primario es la acción
  del pie, separado 16 px del borde superior del pie.
- **Avisos (toasts):** abajo a la izquierda, junto a la columna de módulos,
  para no tapar las acciones del pie de los diálogos.

- **Diálogos de crear y editar:** el foco empieza en el primer campo. El botón
  dice la acción: "Crear", "Generar" o "Importar" al crear, "Guardar" al editar.
  "Déjala vacía para conservarla" solo aparece si ya hay un secreto guardado.

## Pantallas vacías

Todas usan `EmptyState` (`app/src/components/EmptyState.vue`): tarjeta a todo el
ancho con el icono del módulo, un título y la acción para empezar. Mientras la
vista está vacía, el encabezado no repite esa acción ni muestra controles sin
uso. Un filtro sin resultados no es una vista vacía: lleva un texto neutro.

## Iconos

Lucide (`lucide-vue-next`), trazo de 1.5–2 px, 16 px en listas y 20 px en la
columna de módulos. Los títulos de las vistas no llevan icono: ya está en la
columna de módulos y en la pestaña. Logos de distribuciones y sistemas (Simple Icons) en la
lista de hosts.

## Estructura de la ventana

```
┌────┬──────────────┬──────────────────────────────────────────────┐
│ ic │ barra        │ pestañas: terminal · SFTP · host · monitor   │
│ on │ lateral      │                                              │
│ os │ (grupos,     │              área de trabajo                 │
│    │ búsqueda)    │      (paneles divididos en la terminal)      │
├────┴──────────────┴──────────────────────────────────────────────┤
│ barra de estado: bóveda · monitoreo · Zabbix · túneles · transf.  │
└──────────────────────────────────────────────────────────────────┘
```

- **Barra de título nativa** del sistema; las pestañas van debajo.
- **Columna de módulos** (iconos): Hosts, Llaves, SFTP, Docker, Sistema,
  Minecraft, Escritorios, Monitoreo, Zabbix, Automatizaciones; Ajustes abajo.
  Cabe completa en una ventana de 720 px de alto.
- **Barra lateral** contextual al módulo, redimensionable y plegable. Siempre
  lista algo útil: hosts, servidores, flujos o secciones de Ajustes. Túneles,
  Identidades, Hosts conocidos e Importar y exportar comparten una.
- **Sin selectores duplicados:** lo que se elige en la barra lateral solo
  aparece dentro de la vista cuando la barra está plegada
  (`app/src/stores/navigation.ts`).
- **Ajustes** usa todo el ancho, con dos bloques por sección que se apilan en
  ventanas de hasta 1190 px. El registro de acciones ocupa un solo bloque.
- **Área de trabajo** con pestañas de cualquier tipo, reordenables y
  divisibles. Cada pestaña lleva el icono de su módulo
  (`app/src/utils/navigation.ts`); si no caben, se desplazan y el botón de
  nueva terminal sigue visible.
- **Barra de estado** siempre visible: estado de la bóveda, resumen del
  monitoreo (`23/24 arriba · 1 caído`, con la caída en rojo), problemas de Zabbix, túneles activos,
  transferencias en curso y versión.
- **Broadcast activo**: borde `accent` en los paneles afectados y aviso fijo en
  la pestaña.

## Textos

- Los contadores respetan el singular: "1 sesión", "2 sesiones" (plurales de
  vue-i18n).
- Español neutro, en segunda persona ("Conecta", "Tu bóveda"), breve.
- Los errores dicen qué pasó y qué hacer ("No se pudo conectar: tiempo de
  espera agotado. Revisa la dirección o el firewall.").
- Las acciones destructivas nombran el objeto ("Borrar 3 hosts").
- Todo texto pasa por vue-i18n.

## Lecciones de los mockups

Los [mockups](mockups/README.md) fijan el aspecto general. Al implementar se
corrige lo que el generador hizo de forma inconsistente:

- **Iconos de la columna de módulos fijos** en todas las pantallas (Hosts:
  `server`, Llaves: `key-round`, SFTP: `folder`, Monitoreo: `activity`,
  Zabbix: `z` en recuadro, Automatizaciones: `workflow`, Ajustes: `settings`).
  La columna usa la etiqueta corta "Flujos" para Automatizaciones; título,
  pestaña y ayuda no cambian.
- **Iconos fijos en la barra de estado**: los problemas de Zabbix usan el
  triángulo de advertencia, no el círculo de "caído".
- **Bóveda bloqueada**: no se muestran pestañas, barra lateral ni datos; solo
  la tarjeta de desbloqueo. Sin "Abrir otra bóveda" (hay una sola bóveda).
- **Un solo botón primario por panel** (lista, detalle, diálogo). En Hosts, por
  ejemplo, "Nuevo host" en la lista y "Terminal" en el detalle. Acciones
  repetidas por fila ("Reconocer", "Usar") van como botones secundarios o de
  texto.
- Severidades de Zabbix con sus colores exactos (en los mockups, Alta y Media
  se confunden).
- Sin etiquetas de relleno ("Huellas de ejemplo") ni erratas ("Desrargar").

## Cómo se mantiene

1. **Tokens en un solo lugar** (`app/src/theme/`): generan el preset de
   PrimeVue (Aura, claro y oscuro), las variables para Tailwind
   (`tailwindcss-primeui`), el tema de xterm.js y la paleta de ECharts.
   PrimeVue va en la capa CSS `primevue` (`app/src/main.ts`), así los estilos
   propios de `style.css` ganan sin subir la especificidad. Sin la capa,
   PrimeVue se inyecta después y se impone. `app/e2e/ui-foundation.spec.ts`
   comprueba las medidas reales en el navegador.
2. **Lint**: no se permiten colores hex fuera de `app/src/theme/`; solo los
   SVG de marca de `app/src/assets/brand/` llevan los suyos.
3. **Componentes propios** sobre PrimeVue para piezas repetidas: `StatusDot`,
   `UptimeBar`, `HostRow`, `SeverityBadge`, `KeyFingerprint`, `ModuleRail`,
   `StatusBar`.
4. **Catálogo de componentes** (Storybook con Vue 3 + Vite) en claro y oscuro,
   con capturas comparadas en CI para detectar cambios visuales.
5. Toda pantalla nueva se valida contra esta guía y los mockups.
