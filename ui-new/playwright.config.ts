import {defineConfig, devices} from "@playwright/test";
import {mkdtempSync} from "node:fs";
import {tmpdir} from "node:os";
import {join, resolve} from "node:path";

/**
 * End-to-end tests: the real gateway binary, the embedded UI that it serves and
 * the mock controller (livisi-shc-mock) that checks every request against the
 * API reference. Build first: `pnpm build:copy` and `cargo build` in ../api.
 *
 * Needs a Postgres: E2E_DATABASE_URL_BASE (default postgres://postgres:postgres@127.0.0.1:5432),
 * with the databases e2e_main, e2e_basic and e2e_standalone.
 */
const binaries = resolve(process.env.E2E_BIN_DIR ?? "../api/target/debug");
const exe = process.platform === "win32" ? ".exe" : "";
const databases = process.env.E2E_DATABASE_URL_BASE ?? "postgres://postgres:postgres@127.0.0.1:5432";

export const PORTS = {shc: 19080, control: 19081, gateway: 18001, basicGateway: 18002, standaloneGateway: 18003, phone: 19082, outside: 19083};
const shcUrl = `http://127.0.0.1:${PORTS.shc}`;

const gatewayEnv = (listen: number, database: string, extra: Record<string, string>) => ({
    BASE_URL: shcUrl,
    SHC_EVENTS_PORT: String(PORTS.shc),
    USERNAME: "admin",
    PASSWORD: "shc-secret",
    LISTEN_ADDR: `127.0.0.1:${listen}`,
    KV_PATH: mkdtempSync(join(tmpdir(), "livisi-e2e-")),
    DATABASE_URL: `${databases}/${database}`,
    // The weather and the price of power; `outside-rules.spec.ts` answers there, and otherwise nobody does.
    WEATHER_URL: `http://127.0.0.1:${PORTS.outside}`,
    PRICES_URL: `http://127.0.0.1:${PORTS.outside}`,
    RUST_LOG: "warn",
    ...extra
});

export default defineConfig({
    testDir: "./e2e",
    // Live tests talk to a real SHC and have their own config (no mock/gateway).
    testIgnore: /.*\.live\.spec\.ts/,
    // The mock controller is shared, so the specs run one after the other.
    workers: 1,
    fullyParallel: false,
    retries: process.env.CI ? 1 : 0,
    reporter: [["list"]],
    use: {baseURL: `http://127.0.0.1:${PORTS.gateway}`, trace: "retain-on-failure"},
    projects: [{name: "chromium", use: {...devices["Desktop Chrome"]}}],
    webServer: [
        {
            command: `${join(binaries, "livisi-shc-mock" + exe)}`,
            env: {MOCK_SHC_ADDR: `127.0.0.1:${PORTS.shc}`, MOCK_CONTROL_ADDR: `127.0.0.1:${PORTS.control}`},
            url: `http://127.0.0.1:${PORTS.control}/control/violations`,
            reuseExistingServer: !process.env.CI
        },
        {
            command: join(binaries, "api" + exe),
            env: gatewayEnv(PORTS.gateway, "e2e_main", {AUTH_MODE: "none", SMS_URL: `http://127.0.0.1:${PORTS.phone}/sms`}),
            url: `http://127.0.0.1:${PORTS.gateway}/health/ready`,
            reuseExistingServer: !process.env.CI
        },
        {
            command: join(binaries, "api" + exe),
            env: gatewayEnv(PORTS.basicGateway, "e2e_basic", {AUTH_MODE: "basic", BASIC_USERNAME: "sam", BASIC_PASSWORD: "geheim"}),
            url: `http://127.0.0.1:${PORTS.basicGateway}/health/ready`,
            reuseExistingServer: !process.env.CI
        },
        {
            command: join(binaries, "api" + exe),
            env: gatewayEnv(PORTS.standaloneGateway, "e2e_standalone", {AUTH_MODE: "none", MODE: "standalone"}),
            url: `http://127.0.0.1:${PORTS.standaloneGateway}/health/ready`,
            reuseExistingServer: !process.env.CI
        }
    ]
});
