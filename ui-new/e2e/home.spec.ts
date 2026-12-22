import {devices, expect, test, type Page} from "@playwright/test";
import {mock} from "./mock";

test.afterEach(async ({request}) => mock(request).expectNoViolations());

const sidewaysOverflow = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);

test("a tap on a plug reaches the controller and stays after a reload", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await page.goto("/ui/home");
    await page.getByRole("button", {name: /^Energy/}).click();
    const plug = page.getByRole("switch", {name: "Switch PC"});
    const before = await plug.getAttribute("aria-checked");
    const after = before === "true" ? "false" : "true";
    await plug.click();
    await expect(plug).toHaveAttribute("aria-checked", after);
    await expect.poll(async () => (await api.requestsTo("POST", "/action")).length).toBe(1);
    const [action] = await api.requestsTo("POST", "/action");
    expect(action.body).toMatchObject({type: "SetState", params: {onState: {value: after === "true"}}});
    await expect(page.getByText("Switching failed")).toHaveCount(0);
});

test("the way from the overview to a room and to one of its devices", async ({page}) => {
    await page.goto("/ui/home");
    await page.getByRole("button", {name: /^Climate/}).click();
    await page.getByRole("link", {name: "Wintergarten", exact: true}).click();
    await expect(page.getByRole("heading", {level: 1, name: "Wintergarten"})).toBeVisible();
    await page.getByRole("button", {name: /^Heizkörperthermostat/}).click();
    await expect(page.getByRole("complementary", {name: "Selected device"})).toContainText("Heizkörperthermostat");
    await page.getByRole("link", {name: "All details"}).click();
    await expect(page.getByText("Serial number")).toBeVisible();
});

test("the controller's radiators can be found by their room", async ({page}) => {
    await page.goto("/ui/devices");
    await page.getByRole("searchbox").fill("gästebad thermostat");
    await expect(page.getByRole("button", {name: /^Heizkörperthermostat/})).toHaveCount(1);
});

test.describe("on a phone", () => {
    const {viewport, isMobile, hasTouch, deviceScaleFactor} = devices["Pixel 7"];
    test.use({viewport, isMobile, hasTouch, deviceScaleFactor});

    test("the last device of the list opens where it is, and the back button closes it", async ({page}) => {
        await page.goto("/ui/devices");
        const tiles = page.getByRole("button", {name: /^(Heizkörperthermostat|Raumklima)/});
        await tiles.last().scrollIntoViewIfNeeded();
        const scrolled = await page.evaluate(() => window.scrollY);
        await tiles.last().tap();
        const sheet = page.getByRole("dialog");
        await expect(sheet).toBeInViewport({ratio: 0.95});
        expect(await page.evaluate(() => window.scrollY)).toBe(scrolled);
        await page.goBack();
        await expect(sheet).toHaveCount(0);
        await expect(page).toHaveURL(/\/ui\/devices$/);
    });

    for (const path of ["home", "devices", "automation", "news", "settings", "settings/matter", "settings/network", "states", "states/all", "help"]) {
        test(`/ui/${path} fits the width of the screen`, async ({page}) => {
            await page.goto(`/ui/${path}`);
            await expect(page.getByRole("heading", {level: 1})).toBeVisible({timeout: 15_000});
            expect(await sidewaysOverflow(page)).toBeLessThanOrEqual(0);
        });
    }
});
