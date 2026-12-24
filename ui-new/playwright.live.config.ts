import {defineConfig} from "@playwright/test";

// Standalone config for the live SHC test. Unlike the default config it starts
// NO mock controller and NO gateway — the live test talks straight to the real
// SHC over HTTP. Run it with the SHC_* env set (see shc-logging.live.spec.ts):
//   pnpm exec playwright test --config=playwright.live.config.ts
export default defineConfig({
    testDir: "./e2e",
    testMatch: /.*\.live\.spec\.ts/,
    reporter: [["list"]],
    use: {trace: "retain-on-failure"}
});
