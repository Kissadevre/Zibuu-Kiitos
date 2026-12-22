import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";

// `tauri dev` loads http://localhost:1420. For browser tests on another
// address, set KIITOS_DEV_HOST (e.g. a VPN address); never 0.0.0.0.
const host = process.env.KIITOS_DEV_HOST || process.env.TAURI_DEV_HOST || "localhost";

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host,
    hmr: { host, port: 1420 },
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    target: "es2022",
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: "vue", test: /\/node_modules\/(?:@vue|vue|vue-router|pinia|vue-i18n|@intlify)\// },
            { name: "chart-renderer", test: /\/node_modules\/zrender\// },
          ],
        },
      },
    },
  },
});
