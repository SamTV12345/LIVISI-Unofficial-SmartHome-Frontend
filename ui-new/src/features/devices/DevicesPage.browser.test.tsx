import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {DevicesPage} from "@/features/devices/DevicesPage";
import {i18next} from "@/language/i18n";
import {aDevice, aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
// Where the sheet is on the screen is a matter of the styles.
import "@/index.css";

const HOME = aHome([
    aDevice("climate", "VRCC", {name: "Raumklima", room: "Bad", states: {temperature: 21.2, setpointTemperature: 21}}),
    aDevice("gone", "RST", {name: "Heizkörper", room: "Wintergarten", state: {isReachable: false}}),
    aDevice("pc", "PSS", {name: "PC", room: "Büro", states: {onState: true}}),
    aDevice("controller", "SHCA", {name: "Zentrale"})
]);
const PHONE = [390, 844] as const;
const DESKTOP = [1280, 860] as const;

let unmount: () => void = () => undefined;
const show = (address = "/devices") => {
    unmount = renderPage(HOME, address, "/devices", <DevicesPage/>);
};
const tile = (name: RegExp) => page.getByRole("button", {name});
const address = () => page.getByTestId("address").element().textContent;
const details = () => page.getByRole("complementary", {name: "Ausgewähltes Gerät"});

describe("DevicesPage", () => {
    beforeEach(async () => {
        await i18next.changeLanguage("de");
    });

    afterEach(() => unmount());

    describe("on a wide screen", () => {
        beforeEach(() => page.viewport(...DESKTOP));

        it("shows the details of the tapped device beside the tiles", async () => {
            show();
            await expect.element(details()).toMatchTextContent("Raumklima");
            await userEvent.click(tile(/^Heizkörper/));
            await expect.element(details()).toMatchTextContent("Prüfe zuerst die Batterien");
            await expect.element(tile(/^Heizkörper/)).toHaveAttribute("aria-pressed", "true");
            await expect.element(tile(/^Raumklima/)).toHaveAttribute("aria-pressed", "false");
            await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
        });

        it("is not left by going back through all the devices that were looked at", async () => {
            show();
            await userEvent.click(tile(/^Heizkörper/));
            await userEvent.click(tile(/^PC/));
            await userEvent.click(page.getByRole("button", {name: "browser back"}));
            await expect.element(page.getByTestId("address")).toHaveTextContent("/before");
        });

        it("sorts the devices into the categories of what they are used for", async () => {
            const lamp = {...aDevice("lamp", "PSSO", {name: "Terrassenlampe"}), tags: {type: "TWallLightId", typeCategory: "TCLightId"}};
            const stereo = {...aDevice("stereo", "PSS", {name: "Anlage"}), tags: {type: "THomeEntertainmentSystemId", typeCategory: "TCEntertainmentId"}};
            unmount = renderPage(aHome([...Object.values(HOME.devices), lamp, stereo]), "/devices", "/devices", <DevicesPage/>);
            await userEvent.click(page.getByRole("button", {name: "Kategorie"}));
            await expect.element(page.getByRole("region", {name: "Entertainment"})).toMatchTextContent("Anlage");
            const listed = Object.fromEntries([...document.querySelectorAll("section[aria-labelledby]")].map((section) => [
                section.querySelector("h2")?.textContent, [...section.querySelectorAll("li button[aria-pressed] .font-medium")].map((entry) => entry.textContent)
            ]));
            expect(listed).toEqual({
                Beleuchtung: ["Terrassenlampe"], Draußen: ["Terrassenlampe"], Entertainment: expect.arrayContaining(["Anlage"]),
                Klima: ["Heizkörper", "Raumklima"], "Ohne Kategorie": ["PC"]
            });
            expect(Object.keys(listed).at(-1)).toBe("Ohne Kategorie");
        });

        it("opens the device of a link", async () => {
            show("/devices?selected=gone");
            await expect.element(details()).toMatchTextContent("Heizkörper");
        });
    });

    describe("on a phone", () => {
        beforeEach(() => page.viewport(...PHONE));

        it("shows the details over the list and not below it", async () => {
            show();
            await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
            await userEvent.click(tile(/^Heizkörper/));
            const sheet = page.getByRole("dialog", {name: "Heizkörper"});
            await expect.element(sheet).toMatchTextContent("Prüfe zuerst die Batterien");
            // Once it has come up, its lower edge is the lower edge of the screen: nobody has to scroll.
            await expect.poll(() => Math.round(sheet.element().getBoundingClientRect().bottom)).toBe(window.innerHeight);
            expect(sheet.element().getBoundingClientRect().top).toBeGreaterThan(0);
        });

        it("closes with the button and with the way back, and stays on the page", async () => {
            show();
            await userEvent.click(tile(/^PC/));
            await userEvent.click(page.getByRole("button", {name: "Schließen"}));
            await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
            await expect.poll(address).toBe("/devices");

            await userEvent.click(tile(/^PC/));
            await expect.element(page.getByRole("dialog")).toBeInTheDocument();
            (document.querySelector("[data-testid=address] + button") as HTMLButtonElement).click();
            await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
            await expect.poll(address).toBe("/devices");
        });

        it("closes a sheet that a link opened without leaving the page", async () => {
            show("/devices?selected=pc");
            await userEvent.click(page.getByRole("button", {name: "Schließen"}));
            await expect.poll(address).toBe("/devices");
        });
    });

    it("switches on the tile without opening the device", async () => {
        await page.viewport(...PHONE);
        const sent: unknown[] = [];
        worker.use(http.post("/action", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({});
        }));
        show();
        await userEvent.click(page.getByRole("switch", {name: "PC schalten"}));
        await expect.element(tile(/^PC/)).toMatchTextContent("Aus");
        await expect.poll(() => sent).toHaveLength(1);
        expect(sent[0]).toMatchObject({target: "/capability/pc-onState", namespace: "CosipDevices.RWE", params: {onState: {value: false}}});
        await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
    });

    it("finds devices by name, room and kind, and those with a problem", async () => {
        await page.viewport(...DESKTOP);
        show();
        await expect.element(page.getByText("3 Geräte. Eines braucht Aufmerksamkeit.")).toBeInTheDocument();
        const search = page.getByRole("searchbox");
        await userEvent.fill(search, "steckdose büro");
        await expect.element(tile(/^PC/)).toBeInTheDocument();
        await expect.element(tile(/^Heizkörper/)).not.toBeInTheDocument();

        await userEvent.fill(search, "gibt es nicht");
        await expect.element(page.getByText(/Kein Gerät passt dazu/)).toBeInTheDocument();

        await userEvent.fill(search, "");
        await userEvent.click(page.getByRole("button", {name: "Mit Problem (1)"}));
        await expect.element(tile(/^Heizkörper/)).toBeInTheDocument();
        await expect.element(tile(/^PC/)).not.toBeInTheDocument();
    });

    it("sorts the devices by what they are, and folds a group", async () => {
        await page.viewport(...DESKTOP);
        show();
        await userEvent.click(page.getByRole("button", {name: "Gerätetyp"}));
        await expect.element(page.getByRole("region", {name: "Steckdose"})).toMatchTextContent("Büro");
        await expect.element(tile(/^PC/)).toBeVisible();
        await userEvent.click(page.getByRole("heading", {name: "Steckdose"}));
        await expect.element(tile(/^PC/)).not.toBeInTheDocument();
        await expect.element(tile(/^Heizkörper/)).toBeVisible();
    });
});
