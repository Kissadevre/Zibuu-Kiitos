import {defineConfig} from '@playwright/test'
export default defineConfig({
 testDir:'./e2e',outputDir:'/tmp/kiitos-e2e-results',fullyParallel:false,workers:1,timeout:30000,
 use:{baseURL:process.env.E2E_BASE_URL,channel:'chrome',headless:false,trace:'retain-on-failure',viewport:{width:1440,height:900}},
 reporter:[['list']],
})
