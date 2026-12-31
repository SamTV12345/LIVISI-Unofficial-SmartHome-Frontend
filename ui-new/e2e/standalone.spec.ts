import {expect, test} from "@playwright/test";
import {PORTS} from "../playwright.config";

test.use({baseURL: `http://127.0.0.1:${PORTS.standaloneGateway}`});

const PAGES = [
    "home", "devices", "devices/add", "devices/add/select", "services", "services/mobile-access", "automation", "automation/rules", "heating-report", "states", "states/all", "news",
    "settings", "settings/deviceDrivers", "settings/network", "settings/lan", "settings/wlan", "settings/deviceLocations", "settings/general",
    "settings/controller", "settings/logging", "settings/email", "settings/matter", "settings/homekit", "settings/mqtt", "settings/watchdog", "settings/restore", "settings/keys",
    "settings/local-tokens", "settings/receiver", "settings/factory-reset", "settings/sentry", "settings/notifications", "settings/events", "help/about"
];

/** This gateway has no radio, so it cannot search for devices; and nobody can know the sun of an unknown place. */
const EXPECTED = [/: 501 POST .*\/action$/, /: 400 GET .*\/service\/sun-times$/];

test("without a controller no page complains that it does not answer", async ({page}) => {
    test.setTimeout(120_000);
    const failed: string[] = [];
    page.on("response", (response) => {
        if (response.status() >= 400) failed.push(`${new URL(page.url()).pathname}: ${response.status()} ${response.request().method()} ${response.url()}`);
    });
    for (const path of PAGES) {
        await page.goto(`/ui/${path}`);
        await expect(page.getByRole("heading", {level: 1}), path).toBeVisible();
        await page.waitForLoadState("networkidle");
        await expect(page.getByText(/controller (does not|is not) (answer|reach)/i), path).toHaveCount(0);
    }
    expect(failed.filter((entry) => !EXPECTED.some((known) => known.test(entry)))).toEqual([]);
});

test("what needs a controller says so instead of sending people to look for one", async ({page, request}) => {
    // Pairing needs a radio, so the device is made up; the refusal is the gateway's own.
    await page.route("**/api/all", async (route) => {
        const response = await route.fetch();
        const home = await response.json();
        home.devices.plug = {
            id: "plug", type: "PSS", product: "CosipDevices.RWE", manufacturer: "RWE", version: "1.0", serialNumber: "sn", config: {name: "Lamp"}, tags: {},
            capabilities: ["/capability/switch"], capabilityState: [{id: "switch", state: {onState: {value: false, lastChanged: "2026-12-30T10:00:00Z"}}}]
        };
        await route.fulfill({response, json: home});
    });
    await page.goto("/ui/devices/plug");
    await page.getByRole("button", {name: /^(Turn|Switch) on$/}).first().click();
    await expect(page.getByText("The gateway cannot do this without a controller yet.").first()).toBeVisible();
    expect((await request.get("/api/all")).ok()).toBe(true);
});

test("the place of the home is kept without a controller, and the sun rises there", async ({page}) => {
    await page.goto("/ui/settings/general");
    // Another place than the one an earlier run has left, or there would be nothing to save.
    const place = await page.getByLabel(/^Location/).inputValue() === "49.28,6.80" ? "49.23,7.00" : "49.28,6.80";
    await page.getByLabel(/^Location/).fill(place);
    await page.getByRole("button", {name: "Save"}).click();
    await expect(page.getByText("Saved.")).toBeVisible();
    await page.reload();
    await expect(page.getByLabel(/^Location/)).toHaveValue(place);
    const sun = page.waitForResponse("**/service/sun-times");
    await page.goto("/ui/services");
    expect((await sun).status()).toBe(200);
});
