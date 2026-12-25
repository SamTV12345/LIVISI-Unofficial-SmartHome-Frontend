import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {AutomationsPage} from "@/features/automation/AutomationsPage";
import {i18next} from "@/language/i18n";
import {aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
import type {Interaction} from "@/models/Interaction";

const automation = (id: string, name: string, rest: Partial<Interaction> = {}) =>
    ({id, name, created: "", modified: "", rules: [{triggers: [{}], actions: []}], tags: {description: `Was ${name} tut`}, ...rest}) as Interaction;

let unmount: () => void = () => undefined;
const show = (interactions: Interaction[]) => {
    unmount = renderPage(aHome([], {interactions}), "/automation", "/automation", <AutomationsPage/>);
};
const theSwitch = (name: string) => page.getByRole("switch", {name: `${name} ein- oder ausschalten`});

describe("AutomationsPage", () => {
    beforeEach(async () => {
        await i18next.changeLanguage("de");
    });

    afterEach(() => unmount());

    it("switches an automation off and saves it that way", async () => {
        const saved: Interaction[] = [];
        worker.use(http.put("/interaction/:id", async ({request}) => {
            const body = await request.json() as Interaction;
            saved.push(body);
            return HttpResponse.json(body);
        }));
        show([automation("a", "Flur Licht")]);
        await expect.element(theSwitch("Flur Licht")).toBeChecked();
        await userEvent.click(theSwitch("Flur Licht"));
        await expect.poll(() => saved).toHaveLength(1);
        expect(saved[0]).toMatchObject({id: "a", name: "Flur Licht", tags: {description: "Was Flur Licht tut"}});
        expect(saved[0].validFrom?.startsWith("2000-")).toBe(true);
        await expect.element(theSwitch("Flur Licht")).not.toBeChecked();
        await expect.element(theSwitch("Flur Licht")).toBeEnabled();
    });

    it("goes back when it could not be saved", async () => {
        worker.use(http.put("/interaction/:id", () => new HttpResponse("no", {status: 502})));
        show([automation("a", "Flur Licht")]);
        await userEvent.click(theSwitch("Flur Licht"));
        await expect.element(page.getByText("Szenario konnte nicht gespeichert werden.", {exact: true})).toBeInTheDocument();
        await expect.element(theSwitch("Flur Licht")).toBeChecked();
    });

    it("does not offer to switch one with a period of its own", async () => {
        show([automation("a", "Ferien", {validFrom: "2020-01-01T00:00:00Z", validTo: "2099-01-01T00:00:00Z"})]);
        await expect.element(theSwitch("Ferien")).toBeDisabled();
    });

    it("runs one at once and offers what nothing starts as a scene", async () => {
        const started: unknown[] = [];
        worker.use(http.post("/interaction/:id/trigger", ({params}) => {
            started.push(params.id);
            return HttpResponse.json({});
        }));
        show([automation("a", "Flur Licht"), automation("b", "Alles aus", {rules: [{triggers: [], actions: []}]})]);
        await userEvent.click(page.getByRole("button", {name: "Flur Licht jetzt ausführen"}));
        await expect.poll(() => started).toEqual(["a"]);
        await userEvent.click(page.getByRole("group", {name: "Szenarien"}).getByRole("button", {name: "Alles aus"}));
        await expect.poll(() => started).toEqual(["a", "b"]);
    });

    it("shows no bare ids of devices that are gone", async () => {
        show([automation("a", "Alt", {tags: {}, rules: [{triggers: [{eventType: "StateChanged", source: "/capability/c28700f45098450eb2411a5bb579cf4d"}], actions: []}]})]);
        await expect.element(page.getByText("Statusänderung, entferntes Gerät → Keine Aktion")).toBeInTheDocument();
    });
});
