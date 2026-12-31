import {expect, type Page, test} from "@playwright/test";
import {resolve} from "node:path";
import {pathToFileURL} from "node:url";

/** The page of the desktop app that asks for the gateway; the app behind it is played here. */
const SETUP_PAGE = pathToFileURL(resolve("../desktop/src/index.html")).href;

type App = {connected: string[], problem?: string};

const open = async (page: Page, {current = null, problem}: {current?: string | null, problem?: string} = {}) => {
    await page.addInitScript(([gateway, failure]) => {
        const app: App = {connected: [], problem: failure ?? undefined};
        Object.assign(window, {
            app,
            __TAURI__: {core: {invoke: async (command: string, args?: {url: string}) => {
                if (command === "current_gateway") return gateway;
                app.connected.push(args!.url);
                if (app.problem) throw app.problem;
            }}}
        });
    }, [current, problem ?? null] as const);
    await page.goto(SETUP_PAGE);
};
const connected = (page: Page) => page.evaluate(() => (window as unknown as {app: App}).app.connected);

test.describe("in German", () => {
    test.use({locale: "de-DE"});

    test("connects to the address that was typed", async ({page}) => {
        await open(page);
        await expect(page.getByRole("heading", {name: "Mit dem Gateway verbinden"})).toBeVisible();
        await expect(page.getByRole("button", {name: /Zurück/})).toBeHidden();
        await page.getByLabel("Adresse des Gateways").fill("192.168.1.10:8000");
        await page.keyboard.press("Enter");
        await expect(page.getByRole("button", {name: "Verbinde…"})).toBeDisabled();
        expect(await connected(page)).toEqual(["192.168.1.10:8000"]);
    });

    test("says why it did not work and lets one try again", async ({page}) => {
        await open(page, {problem: "noGateway"});
        await page.getByLabel("Adresse des Gateways").fill("fritz.box");
        await page.getByRole("button", {name: "Verbinden"}).click();
        await expect(page.getByRole("alert")).toHaveText("Unter dieser Adresse antwortet etwas, aber nicht das Gateway.");
        await expect(page.getByLabel("Adresse des Gateways")).toBeFocused();
        await page.keyboard.type("x");
        await expect(page.getByRole("alert")).toBeHidden();
        await expect(page.getByRole("button", {name: "Verbinden"})).toBeEnabled();
    });
});

test("goes back to the gateway it came from, whatever was typed", async ({page}) => {
    await open(page, {current: "http://192.168.1.10:8000/"});
    await expect(page.getByLabel("Gateway address")).toHaveValue("http://192.168.1.10:8000/");
    await page.getByLabel("Gateway address").fill("something else");
    await page.getByRole("button", {name: "Back to http://192.168.1.10:8000/"}).click();
    expect(await connected(page)).toEqual(["http://192.168.1.10:8000/"]);
});
