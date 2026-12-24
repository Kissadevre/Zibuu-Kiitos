# Identidad de Kiitos

![Hoja de marca](hoja-de-marca.png)

Kiitos es un producto de Zibuu. Comparte su gradiente, su tipografía y sus
formas redondeadas, con un símbolo propio: una «K» de tres piezas.

- **Trazo vertical:** el cursor de la terminal.
- **Ángulo:** el prompt.
- **Óvalo:** un host o servicio activo, y un dedo de la huella de Zibuu. Los
  puntos de las dos íes de la palabra son otros dos.

Eslogan: **Todos tus servidores, en un solo lugar.** / **All your servers, in
one place.**

## Dónde se usa

| Lugar | Archivo |
|---|---|
| Icono de la app e instaladores | `app/src-tauri/icons/` |
| Bandeja en macOS (una tinta; el sistema la colorea) | `app/src-tauri/icons/tray-template.png` |
| Bandeja en Windows y Linux (con fondo propio) | `app/src-tauri/icons/tray.png` |
| Símbolo y logotipo dentro de la app | `app/src/assets/brand/` |
| Favicon (desarrollo en navegador) | `app/public/favicon.svg` |
| Cabecera de los README | `kiitos-banner-{es,en}-{claro,oscuro}.png` |
| Vista previa social de GitHub (se sube a mano en Settings) | `kiitos-social-{es,en}.png` |

«Claro» y «oscuro» se refieren al fondo donde va el logo. A 32 px o menos se usa
la versión pequeña del símbolo, redibujada con trazos más gruesos.

## Color

| Nombre | Valor | Uso |
|---|---|---|
| Celeste | `#67C8F7` | Gradiente, inicio |
| Lavanda | `#A685EF` | Gradiente, centro |
| Rosa | `#FF73B5` | Gradiente, final |
| Tinta | `#08143B` | Palabra sobre claro, fondo del icono |
| Noche | `#080D22` | Fondos oscuros |
| Papel | `#F8FBFF` | Fondos claros |

El gradiente es solo para la marca. La interfaz sigue con los tokens de la
[guía de interfaz](../UI.md).

## Reglas

- Margen libre alrededor igual, como mínimo, al ancho del trazo vertical.
- Ancho mínimo del logotipo horizontal: 96 px. Por debajo, solo el símbolo.
- Sobre fotos o fondos de color, versión de una tinta.
- No se cambia el orden del gradiente, no se gira el símbolo ni se quita el
  óvalo.
- El nombre no se escribe con otra fuente para sustituir al logotipo.
