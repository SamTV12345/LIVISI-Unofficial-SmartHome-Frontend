import {expect, test, type Page} from "@playwright/test";

const KEYCLOAK = "http://keycloak.test/realms/home";
const CLIENT = "livisi";

type Session = {expiresIn: number, token?: string};

/** The gateway runs without a login; the page is told otherwise and Keycloak is made up. */
const withKeycloak = async (page: Page, {expiresIn, token = "old"}: Session, answer: () => {status: number, json: object} | "down") => {
    const renewals: string[] = [];
    await page.route("**/api/server", (route) => route.fulfill({json: {
        authMode: "oidc", basicAuth: false, oidcConfigured: true,
        oidcConfig: {authority: KEYCLOAK, clientId: CLIENT, redirectUri: `${new URL(route.request().url()).origin}/ui/logincom`, scope: "openid"}
    }}));
    const headers = {"access-control-allow-origin": "*", "access-control-allow-headers": "*"};
    await page.route("http://keycloak.test/**", async (route) => {
        const url = route.request().url();
        if (url.endsWith("openid-configuration")) return route.fulfill({headers, json: {
            issuer: KEYCLOAK, authorization_endpoint: `${KEYCLOAK}/auth`, token_endpoint: `${KEYCLOAK}/token`, jwks_uri: `${KEYCLOAK}/certs`
        }});
        if (url.endsWith("/token")) {
            renewals.push(new URLSearchParams(route.request().postData() ?? "").get("refresh_token") ?? "");
            const reply = answer();
            return reply === "down" ? route.abort() : route.fulfill({headers, ...reply});
        }
        return route.fulfill({contentType: "text/html", body: "<h1>Keycloak</h1>"});
    });
    await page.goto("/ui/logincom");
    await page.evaluate(([key, user]) => sessionStorage.setItem(key, user), [`oidc.user:${KEYCLOAK}:${CLIENT}`, JSON.stringify({
        access_token: token, refresh_token: "refresh-1", token_type: "Bearer", scope: "openid", profile: {sub: "sam"},
        expires_at: Math.floor(Date.now() / 1000) + expiresIn
    })]);
    return renewals;
};

const notActive = () => ({status: 400, json: {error: "invalid_grant", error_description: "Token is not active"}});
const loginButton = (page: Page) => page.getByRole("main").getByRole("button");

test("a session that ended while the app was closed leads to the login button, and that to Keycloak", async ({page}) => {
    await withKeycloak(page, {expiresIn: -60}, notActive);
    await page.goto("/ui/devices");
    await expect(page).toHaveURL(/\/logincom$/);
    await expect(loginButton(page)).toBeVisible();
    await expect.poll(() => page.evaluate(() => Object.keys(sessionStorage).some((key) => key.startsWith("oidc.user")))).toBe(false);
    await loginButton(page).click();
    await expect(page).toHaveURL(/^http:\/\/keycloak\.test\/realms\/home\/auth\?.*client_id=livisi/);
});

test("a session that ends while the app is open leads to the login button without a request", async ({page}) => {
    await page.clock.install();
    const renewals = await withKeycloak(page, {expiresIn: 300}, notActive);
    await page.goto("/ui/devices");
    await expect(page.getByRole("heading", {level: 1})).toBeVisible();
    await expect(page).toHaveURL(/\/devices$/);
    expect(renewals).toEqual([]);

    await page.clock.runFor(5 * 60_000);
    await expect(page).toHaveURL(/\/logincom$/);
    await expect(loginButton(page)).toBeVisible();
    // Everything that found the token stale shared one attempt.
    expect(renewals).toEqual(["refresh-1"]);
});

test("a living session is renewed once and the requests carry the new token", async ({page}) => {
    const renewals = await withKeycloak(page, {expiresIn: -60}, () => ({status: 200, json: {access_token: "new", refresh_token: "refresh-2", token_type: "Bearer", expires_in: 300}}));
    const home = page.waitForRequest("**/api/all");
    await page.goto("/ui/devices");
    expect((await home).headers().authorization).toBe("Bearer new");
    await expect(page).toHaveURL(/\/devices$/);
    expect(renewals).toEqual(["refresh-1"]);
});

test("a Keycloak that cannot be reached does not end the session", async ({page}) => {
    await page.clock.install();
    const renewals = await withKeycloak(page, {expiresIn: 300}, () => "down");
    await page.goto("/ui/devices");
    await expect(page.getByRole("heading", {level: 1})).toBeVisible();
    await page.clock.runFor(4 * 60_000);
    await expect.poll(() => renewals.length).toBeGreaterThan(0);
    await expect(page).toHaveURL(/\/devices$/);
    expect(await page.evaluate(() => Object.keys(sessionStorage).some((key) => key.startsWith("oidc.user")))).toBe(true);
});
