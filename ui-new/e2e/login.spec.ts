import {expect, test} from "@playwright/test";
import {PORTS} from "../playwright.config";

const base = `http://127.0.0.1:${PORTS.basicGateway}`;
const basic = (user: string, password: string) => ({Authorization: "Basic " + Buffer.from(`${user}:${password}`).toString("base64")});

test.describe("a gateway with basic authentication", () => {
    test("refuses data without credentials", async ({request}) => {
        for (const path of ["/device", "/location", "/status", "/events/stats"]) {
            const response = await request.get(base + path);
            expect(response.status(), path).toBe(401);
            expect(response.headers()["www-authenticate"]).toContain("Basic");
        }
    });

    test("stays reachable for the probes", async ({request}) => {
        expect((await request.get(base + "/health/live")).ok()).toBe(true);
        expect((await request.get(base + "/health/ready")).ok()).toBe(true);
    });

    test("refuses wrong credentials and accepts the right ones", async ({request}) => {
        expect((await request.get(base + "/device", {headers: basic("sam", "falsch")})).status()).toBe(401);
        expect((await request.get(base + "/device", {headers: basic("sam", "geheim")})).ok()).toBe(true);
    });

    test("logs in through the UI and stays logged in on the next page", async ({page}) => {
        await page.goto(`${base}/ui/logincom`);
        await page.getByLabel(/user|benutzer/i).first().fill("sam");
        await page.getByLabel(/pass/i).first().fill("geheim");
        await page.locator("button[type=submit]").click();
        await expect(page).toHaveURL(/\/ui\/(home)?/);
        await page.goto(`${base}/ui/home`);
        await expect(page.getByText(/device is on\.|devices are on\./).first()).toBeVisible({timeout: 15_000});
    });

    test("does not log in with a wrong password", async ({page}) => {
        await page.goto(`${base}/ui/logincom`);
        await page.getByLabel(/user|benutzer/i).first().fill("sam");
        await page.getByLabel(/pass/i).first().fill("falsch");
        await page.locator("button[type=submit]").click();
        await expect(page).toHaveURL(/logincom/);
    });

    test("says so when there were too many attempts", async ({page}) => {
        await page.route("**/login", (route) => route.request().method() === "POST"
            ? route.fulfill({status: 429, contentType: "application/json", body: JSON.stringify("Too many attempts")})
            : route.continue());
        await page.goto(`${base}/ui/logincom`);
        await page.getByLabel(/user|benutzer/i).first().fill("sam");
        await page.getByLabel(/pass/i).first().fill("geheim");
        await page.locator("button[type=submit]").click();
        await expect(page.getByText(/too many attempts/i).first()).toBeVisible();
    });
});
