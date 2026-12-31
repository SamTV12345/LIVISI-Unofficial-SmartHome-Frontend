import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {GatewayRulesPage} from "@/features/automation/gatewayRules/GatewayRulesPage";
import type {GatewayRule} from "@/features/automation/gatewayRules/gatewayRules";
import {i18next} from "@/language/i18n";
import {aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";

let unmount: () => void = () => undefined;
const candidate = (id: string, name: string, abilities: string[]) => ({id, name, room: "Bad", abilities, reachable: true, selected: false});

describe("the rules of the gateway", () => {
    const sent: GatewayRule[] = [];

    beforeEach(async () => {
        await i18next.changeLanguage("de");
        sent.length = 0;
        const rules: unknown[] = [];
        worker.use(
            http.get("/rules", () => HttpResponse.json({rules, sources: {calendar: "", price_zone: "DE-LU"}, problems: []})),
            http.get("/exposure/homekit", () => HttpResponse.json({active: false, pairing: null, devices: [candidate("plug", "Lampe", ["switch"]), candidate("climate", "Raumklima", ["thermostat"])]})),
            http.put("/rules/:id", async ({request}) => {
                const rule = await request.json() as GatewayRule;
                sent.push(rule);
                rules.push({rule, holds: null, actedAt: null, error: "Die Zentrale antwortet nicht."});
                return HttpResponse.json(rule);
            })
        );
        unmount = renderPage(aHome([]), "/automation/rules", "/automation/rules", <GatewayRulesPage/>);
    });

    afterEach(() => unmount());

    it("offers each action the devices that can do it, and says afterwards what went wrong", async () => {
        await userEvent.click(page.getByRole("button", {name: "Regel hinzufügen"}));
        await userEvent.fill(page.getByLabelText("Name"), "Sturm");
        await userEvent.selectOptions(page.getByRole("combobox", {name: "Wetter"}), "Windböen");
        await userEvent.selectOptions(page.getByRole("combobox", {name: "Vergleich"}), "über");
        await userEvent.fill(page.getByLabelText("Grenze (km/h)"), "60.5");
        const device = page.getByRole("combobox", {name: "Gerät"});
        await expect.element(device.getByRole("option", {name: "Raumklima (Bad)"})).not.toBeInTheDocument();
        await userEvent.selectOptions(page.getByRole("combobox", {name: "Aktion"}), "Solltemperatur setzen");
        await userEvent.selectOptions(device, "Raumklima (Bad)");
        await userEvent.fill(page.getByLabelText("Temperatur (°C)"), "17.5");
        await userEvent.click(page.getByRole("button", {name: "Speichern"}).first());

        await expect.element(page.getByText("Fehler: Die Zentrale antwortet nicht.")).toBeInTheDocument();
        expect(sent).toMatchObject([{
            name: "Sturm", enabled: true, afterwards: [],
            trigger: {kind: "weather", value: "wind", above: true, limit: 60.5},
            actions: [{kind: "temperature", device: "climate", celsius: 17.5}]
        }]);
    });

    it("does not save a rule without a device", async () => {
        await userEvent.click(page.getByRole("button", {name: "Regel hinzufügen"}));
        await userEvent.fill(page.getByLabelText("Name"), "Leer");
        await userEvent.click(page.getByRole("button", {name: "Speichern"}).first());
        await expect.element(page.getByLabelText("Name")).toBeInTheDocument();
        expect(sent).toEqual([]);
    });
});
