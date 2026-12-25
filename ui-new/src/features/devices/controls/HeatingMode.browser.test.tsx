import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {DevicesPage} from "@/features/devices/DevicesPage";
import {i18next} from "@/language/i18n";
import {aDevice, aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
import "@/index.css";

const HOME = aHome([aDevice("rst", "RST", {name: "Heizkörper", room: "Bad", states: {operationMode: "Auto", pointTemperature: 21}})]);
const manual = () => page.getByRole("radio", {name: /^Manuell/});
const automatic = () => page.getByRole("radio", {name: /^Automatisch/});

describe("HeatingMode", () => {
    let unmount: () => void = () => undefined;
    beforeEach(async () => {
        await i18next.changeLanguage("de");
        await page.viewport(1280, 860);
    });
    afterEach(() => unmount());

    it("switches a radiator to manual", async () => {
        const sent: unknown[] = [];
        worker.use(http.post("/action", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({});
        }));
        unmount = renderPage(HOME, "/devices", "/devices", <DevicesPage/>);
        await expect.element(automatic()).toBeChecked();
        await userEvent.click(page.getByText("Manuell", {exact: true}));
        await expect.element(manual()).toBeChecked();
        await expect.poll(() => sent).toHaveLength(1);
        expect(sent[0]).toMatchObject({target: "/capability/rst-operationMode", namespace: "CosipDevices.RWE", params: {operationMode: {value: "Manu"}}});
        await expect.element(manual()).toBeEnabled();
        await expect.element(manual()).toBeChecked();
    });

    it("goes back when the controller refuses", async () => {
        worker.use(http.post("/action", () => new HttpResponse("no", {status: 502})));
        unmount = renderPage(HOME, "/devices", "/devices", <DevicesPage/>);
        await userEvent.click(page.getByText("Manuell", {exact: true}));
        await expect.element(page.getByText("Der Modus konnte nicht geändert werden.", {exact: true})).toBeInTheDocument();
        await expect.element(automatic()).toBeChecked();
    });
});
