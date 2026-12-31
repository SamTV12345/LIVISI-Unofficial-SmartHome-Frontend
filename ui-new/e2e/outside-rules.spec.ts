import {expect, test, type Page} from "@playwright/test";
import {createServer, type Server} from "node:http";
import {PORTS} from "../playwright.config";
import {mock} from "./mock";

const PLUG = "3ab75667305a4db88fa62c3944fda20a";

/** The weather service, the power exchange and a calendar. */
const outside = {temperature: 8, seen: [] as string[]};
let server: Server;

test.beforeAll(async () => {
    server = createServer((request, response) => {
        outside.seen.push(request.url ?? "");
        const now = Math.floor(Date.now() / 1000);
        if (request.url?.startsWith("/v1/forecast")) {
            response.end(JSON.stringify({current: {temperature_2m: outside.temperature, precipitation: 0, wind_gusts_10m: 20}}));
        } else if (request.url?.startsWith("/price")) {
            response.end(JSON.stringify({unix_seconds: [now - 900, now + 900], price: [31, 80]}));
        } else {
            response.end("<html></html>");
        }
    });
    await new Promise<void>((resolve) => { server.listen(PORTS.outside, "127.0.0.1", resolve); });
});
test.afterAll(() => new Promise<void>((resolve) => { server.close(() => resolve()); server.closeAllConnections(); }));

const switched = async (api: ReturnType<typeof mock>) => (await api.requestsTo("POST", "/action")).map(({body}) => body);
const start = async (page: Page, name: string, kind: string) => {
    await page.goto("/ui/automation");
    await page.getByRole("link", {name: /Rules of the gateway/}).click();
    await page.getByRole("button", {name: "Add a rule"}).click();
    await page.getByLabel("Name").fill(name);
    await page.getByRole("combobox", {name: "When"}).selectOption({label: kind});
};
const choosePlug = async (page: Page) => {
    await page.getByLabel("Device").selectOption(PLUG);
    await page.getByRole("button", {name: "Off", exact: true}).click();
};
const remove = async (page: Page, name: string) => {
    if (await page.getByRole("button", {name: `Edit ${name}`}).isVisible()) await page.getByRole("button", {name: `Edit ${name}`}).click();
    await page.getByRole("button", {name: "Delete the rule"}).click();
    await page.getByRole("button", {name: "Delete the rule"}).click();
    await expect(page.getByText("No rules yet.")).toBeVisible();
};

test("cheap power switches a plug off", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await start(page, "Boiler", "Price of power below a value");
    await page.getByLabel("Cents per kWh").fill("3.5");
    await choosePlug(page);
    await page.getByRole("button", {name: "Save"}).first().click();

    await expect(page.getByText(/^Price of power below a value, (is so right now|not known yet)/)).toBeVisible();
    await expect.poll(() => switched(api)).toMatchObject([{type: "SetState", params: {onState: {value: false}}}]);
    expect(outside.seen.some((url) => url.startsWith("/price?bzn=DE-LU&end="))).toBe(true);
    await page.reload();
    await expect(page.getByText(/is so right now, last run/)).toBeVisible();
    await remove(page, "Boiler");
    await api.expectNoViolations();
});

test("mild weather is no frost, but the rule can be tried out", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await start(page, "Frost", "Weather");
    await choosePlug(page);
    await page.getByRole("button", {name: "Save"}).first().click();
    await expect(page.getByText("Weather, is not so right now")).toBeVisible({timeout: 10_000});
    expect(await switched(api)).toEqual([]);
    await page.getByRole("button", {name: "Edit Frost"}).click();
    await page.getByRole("button", {name: "Run now"}).click();
    await expect(page.getByText("The rule was run.").first()).toBeVisible();
    expect(await switched(api)).toHaveLength(1);
    await remove(page, "Frost");
});

test("another program runs a rule with the address that the page shows", async ({page, request}) => {
    const api = mock(request);
    await api.clear();
    await start(page, "Doorbell", "Call from outside (webhook)");
    await choosePlug(page);
    await page.getByRole("button", {name: "Save"}).first().click();
    const address = await page.getByLabel("Address for POST calls").inputValue();
    expect(address).toMatch(/\/hooks\/[0-9a-f]{48}$/);
    expect((await request.post(address)).status()).toBe(204);
    expect(await switched(api)).toHaveLength(1);
    await remove(page, "Doorbell");
    expect((await request.post(address)).status()).toBe(404);
});

test("a calendar that is none is named", async ({page}) => {
    await start(page, "Holiday", "Calendar event");
    await expect(page.getByText("First enter the address of your calendar below.")).toBeVisible();
    await page.getByLabel("Text in the title of the event").fill("holiday");
    await choosePlug(page);
    await page.getByRole("button", {name: "Save"}).first().click();
    await page.getByLabel("Address of the calendar (iCal)").fill(`http://127.0.0.1:${PORTS.outside}/calendar`);
    await page.getByRole("button", {name: "Save"}).last().click();
    await expect(page.getByText("The sources were saved.").first()).toBeVisible();
    await expect(page.getByText("The address of the calendar does not lead to a calendar.")).toBeVisible({timeout: 10_000});
    await page.getByLabel("Address of the calendar (iCal)").fill("");
    await page.getByRole("button", {name: "Save"}).last().click();
    await remove(page, "Holiday");
});
