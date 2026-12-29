import { createApp } from "vue";
import { createPinia } from "pinia";
import { createRouter, createWebHashHistory } from "vue-router";
import PrimeVue from "primevue/config";
import App from "./App.vue";
import { isBackendError, logError } from "./api";
import { i18n, primeLocale } from "./i18n";
import { watch } from "vue";
import { useWorkspace } from "./stores/workspace";
import { preset, applyAppearance } from "./theme/tokens";
import "@fontsource/nunito-sans/latin-400.css";
import "@fontsource/nunito-sans/latin-600.css";
import "@fontsource/nunito-sans/latin-700.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "@xterm/xterm/css/xterm.css";
import "./theme/variables.css";
import "./style.css";
window.addEventListener("error", event => logError("uncaught", event.error ?? event.message));
window.addEventListener("unhandledrejection", event => { if (!isBackendError(event.reason)) logError("unhandled", event.reason); });
async function start() {
  if (import.meta.env.VITE_KIITOS_MOCK === "1")
    await (await import("./mock/backend")).installMock();
  const pinia = createPinia();
  const workspace = useWorkspace(pinia);
  await workspace.loadSettings();
  if (workspace.settings) applyAppearance(workspace.settings.theme, workspace.settings.density);
  const prime = { locale: primeLocale(), theme: { preset, options: { darkModeSelector: ".dark", cssLayer: { name: "primevue", order: "theme, base, primevue, components, utilities" } } } };
  const router = createRouter({
    history: createWebHashHistory(),
    routes: [{ path: "/:module?", component: { template: "<span />" } }],
  });
  const application = createApp(App).use(pinia).use(i18n).use(router).use(PrimeVue, prime);
  watch(i18n.global.locale, () => { application.config.globalProperties.$primevue.config.locale = primeLocale(); }, { flush: 'sync' });
  application.mount("#app");
}
void start();
