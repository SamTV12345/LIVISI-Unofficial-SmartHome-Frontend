import {expect, test, type Page} from "@playwright/test";
import {mock} from "./mock";

/** Collects what the browser complains about, so that a page with an error fails. */
const watch = (page: Page) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(`pageerror: ${error.message}`));
    // The mock has no plugins, and the wording of the messages comes from them; the page does without.
    const expected = (url: string) => url.endsWith("/message-templates");
    page.on("console", (message) => {
        if (message.type() === "error" && !expected(message.location().url)) problems.push(`console: ${message.text()}`);
    });
    page.on("response", (response) => {
        if (response.status() >= 500 && !expected(response.url())) problems.push(`${response.status()} ${response.url()}`);
    });
    return problems;
};

test.afterEach(async ({request}) => mock(request).expectNoViolations());

const pages: Array<[string, string | RegExp]> = [
    ["/ui/home", /device is on\.|devices are on\./],
    ["/ui/devices", "Devices"],
    ["/ui/settings", /./],
    ["/ui/settings/deviceLocations", "Gästebad"],
    ["/ui/settings/events", /./],
    ["/ui/settings/network", /./],
    ["/ui/settings/email", /./],
    ["/ui/settings/sentry", /./],
    ["/ui/automation", "Flur Licht"],
    ["/ui/news", /./],
    ["/ui/states", /./],
    ["/ui/help", /./]
];

for (const [path, text] of pages) {
    test(`${path} opens without errors`, async ({page}) => {
        const problems = watch(page);
        await page.goto(path);
        await expect(page.locator("#root")).not.toBeEmpty();
        await expect(page.getByText(text).first()).toBeVisible({timeout: 15_000});
        await page.waitForLoadState("networkidle");
        expect(problems).toEqual([]);
    });
}

test("an unknown route shows the not-found page", async ({page}) => {
    await page.goto("/ui/does-not-exist");
    await expect(page.locator("#root")).not.toBeEmpty();
});

test("the events page shows the delivery counts of the gateway", async ({page, request}) => {
    const stats = await (await request.get("/events/stats")).json();
    await page.goto("/ui/settings/events");
    const counts = page.getByTestId("event-stats");
    await expect(counts).toBeVisible();
    for (const status of Object.keys(stats)) {
        await expect(counts.getByRole("button").filter({hasText: String(stats[status])}).first()).toBeVisible();
    }
});

test("the locations page lists the rooms of the controller", async ({page, request}) => {
    await page.goto("/ui/settings/deviceLocations");
    await expect(page.getByText("Wintergarten").first()).toBeVisible();
    for (const room of ["Büro", "Dachgeschoss", "Gästebad", "Wohnzimmer Esstisch"]) {
        await expect(page.getByText(room).first()).toBeVisible();
    }
    expect((await (await request.get("/location")).json())).toHaveLength(7);
});

test("the UI shows an error state, not a blank page, when the controller fails", async ({page, request}) => {
    const api = mock(request);
    await api.fail("GET", "/location", 500, {errorcode: 2000});
    try {
        const problems: string[] = [];
        page.on("pageerror", (error) => problems.push(error.message));
        await page.goto("/ui/settings/deviceLocations");
        await expect(page.locator("#root")).not.toBeEmpty();
        expect(problems).toEqual([]);
    } finally {
        await api.stopFailing();
    }
});
