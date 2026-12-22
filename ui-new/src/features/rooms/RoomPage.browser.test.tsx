import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {RoomPage} from "@/features/rooms/RoomPage";
import {i18next} from "@/language/i18n";
import {aDevice, aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
import type {Interaction} from "@/models/Interaction";

const at = (startTime: string, value: number) => ({
    triggers: [{subtype: "WeeklyTrigger", properties: {dayOfWeek: 127, startTime}}],
    actions: [{type: "SetState", namespace: "core.RWE", target: "/capability/climate-setpointTemperature", params: {setpointTemperature: {type: "Constant", value}}}]
});
const plan = {id: "plan", name: "Heizplan", tags: {baseTemperatureId_127: "17"}, rules: [at("06:00:00", 21), at("22:00:00", 17)]} as unknown as Interaction;

const HOME = aHome([
    aDevice("climate", "VRCC", {name: "Raumklima", room: "Bad", states: {temperature: 20.8, setpointTemperature: 21.5, humidity: 48}}),
    aDevice("radiator", "RST", {name: "Heizkörper", room: "Bad", states: {temperature: 22}}),
    aDevice("pc", "PSS", {name: "PC", room: "Büro", states: {onState: true}})
], {interactions: [plan]});

let unmount: () => void = () => undefined;

describe("RoomPage", () => {
    const asked: Array<{hours: number, entity: string | null}> = [];

    beforeEach(async () => {
        await i18next.changeLanguage("de");
        await page.viewport(1280, 860);
        asked.length = 0;
        worker.use(http.get("/data/capability", ({request}) => {
            const params = new URL(request.url).searchParams;
            asked.push({hours: (Date.parse(params.get("end") ?? "") - Date.parse(params.get("start") ?? "")) / 3_600_000, entity: params.get("entityId")});
            return HttpResponse.json([]);
        }));
    });

    afterEach(() => unmount());

    it("shows the climate, the plan and the devices of this room only", async () => {
        unmount = renderPage(HOME, "/rooms/Bad", "/rooms/:id", <RoomPage/>);
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Bad");
        await expect.element(page.getByText("Heizt gerade, 48 % Luftfeuchte")).toBeInTheDocument();
        await expect.element(page.getByRole("button", {name: /^Heizkörper/})).toBeInTheDocument();
        await expect.element(page.getByRole("button", {name: /^PC/})).not.toBeInTheDocument();

        const steps = page.getByRole("region", {name: "Heizplan heute"}).getByRole("listitem");
        expect(steps.elements().map((step) => step.textContent?.replace(" läuft gerade", ""))).toEqual(["00:0017,0°", "06:0021,0°", "22:0017,0°"]);
        expect(steps.elements().filter((step) => step.getAttribute("aria-current"))).toHaveLength(1);
        await expect.element(page.getByRole("link", {name: "Plan ändern"})).toHaveAttribute("href", "/automation/plan");
    });

    it("asks for the history of the chosen period", async () => {
        unmount = renderPage(HOME, "/rooms/Bad", "/rooms/:id", <RoomPage/>);
        await expect.element(page.getByText("Keine Verlaufsdaten im gewählten Zeitraum.")).toBeInTheDocument();
        await userEvent.click(page.getByRole("button", {name: "7 Tage"}));
        await expect.poll(() => asked).toEqual([
            {hours: 24, entity: "RWE.VRCC.sn-climate.RoomTemperature"},
            {hours: 24 * 7, entity: "RWE.VRCC.sn-climate.RoomTemperature"}
        ]);
    });

    it("says so when there is no such room", async () => {
        unmount = renderPage(HOME, "/rooms/nowhere", "/rooms/:id", <RoomPage/>);
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Raum nicht gefunden");
    });
});
