# ADR 0001: Tauri 2 + Vue 3 para la aplicación de escritorio

- Estado: Aceptado
- Fecha: 2026-12-21

## Contexto

Kiitos es una app de escritorio de un solo usuario, multiplataforma, con una
terminal SSH como pieza central. El backend se quiere en Rust y el frontend en
un framework conocido por el responsable (Vue, cercano a su experiencia con
Laravel).

## Opciones evaluadas

| Opción | Resultado |
|---|---|
| **Tauri 2 + Vue 3** | Elegida. Backend 100 % Rust, IPC sin red, xterm.js como terminal madura, binarios ligeros. |
| Laravel Rust | Descartada. Es un framework web de servidor (Axum) en beta; sus piezas (HTTP, sesiones, colas, Inertia) no aplican a una app de escritorio sin servidor. Se puede reconsiderar si algún día existe un componente de servidor. |
| GUI en Rust puro (Slint, Iced, egui) | Descartada. Habría que construir la terminal casi desde cero y no se usaría Vue. |
| Dioxus | Descartada. No es Vue y tampoco trae terminal. |
| Electron | Descartada. Backend en Node y binarios pesados. |

## Decisión

Tauri 2 con Vue 3 + TypeScript, PrimeVue (tema Aura, modo styled) con Tailwind
solo para layout, Pinia, vue-i18n, xterm.js y ECharts. pnpm como gestor de
paquetes. La lógica vive en crates Rust independientes de Tauri.

## Consecuencias

- Cada sistema usa una WebView distinta; hay que probar en las tres
  ([multiplataforma](../MULTIPLATAFORMA.md)).
- Los secretos se quedan en Rust y la WebView solo recibe metadatos.
- Patrones familiares de Laravel se replican con crates: migraciones (`sqlx`)
  y validación declarativa (`validator`).
