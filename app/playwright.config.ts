import {defineConfig} from '@playwright/test'
// noVNC and clipboard need a secure context; trust only the explicit test origin.
export default defineConfig({
 testDir:'./e2e',outputDir:'/tmp/kiitos-e2e-results',fullyParallel:false,workers:1,timeout:30000,
 use:{launchOptions:{args:process.env.E2E_BASE_URL ? [`--unsafely-treat-insecure-origin-as-secure=${new URL(process.env.E2E_BASE_URL).origin}`] : []},baseURL:process.env.E2E_BASE_URL,channel:'chrome',headless:false,trace:'retain-on-failure',viewport:{width:1440,height:900}},
 reporter:[['list']],
})
