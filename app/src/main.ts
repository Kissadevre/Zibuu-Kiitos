import { createApp } from "vue";
import { createPinia } from "pinia";
import { createRouter, createWebHashHistory } from "vue-router";
import PrimeVue from "primevue/config";
import App from "./App.vue";
import { i18n } from "./i18n";
import { preset } from "./theme/tokens";
import "@fontsource/nunito-sans/latin-400.css";
import "@fontsource/nunito-sans/latin-600.css";
import "@fontsource/nunito-sans/latin-700.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "@xterm/xterm/css/xterm.css";
import "./theme/variables.css";
import "./style.css";
async function start() {
  if (import.meta.env.VITE_KIITOS_MOCK === "1")
    await (await import("./mock/backend")).installMock();
  const router = createRouter({
    history: createWebHashHistory(),
    routes: [{ path: "/:module?", component: { template: "<span />" } }],
  });
  createApp(App)
    .use(createPinia())
    .use(i18n)
    .use(router)
    .use(PrimeVue, {
      theme: {
        preset,
        options: {
          darkModeSelector: ".dark",
          cssLayer: {
            name: "primevue",
            order: "theme, base, primevue, components, utilities",
          },
        },
      },
    })
    .mount("#app");
}
void start();
