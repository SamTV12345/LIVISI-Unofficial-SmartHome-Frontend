import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {HomePage} from "@/features/home/HomePage";
import {i18next} from "@/language/i18n";
import {aDevice, aHome} from "@/test/devices";
import {renderPage} from "@/test/home";
import {worker} from "@/test/msw/browser";
import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction} from "@/models/Interaction";

let unmount: () => void = () => undefined;
const show = (home: AllThingsResponse) => {
    unmount = renderPage(home, "/home", "/home", <HomePage/>);
};

const climate = (id: string, room: string, temperature: number, setpointTemperature: number, humidity = 50) =>
    aDevice(id, "VRCC", {name: "Raumklima", room, states: {temperature, setpointTemperature, humidity}});
const plug = (name: string, onState: boolean) => aDevice(name, "PSS", {name, room: "Büro", states: {onState}});

describe("HomePage", () => {
    beforeEach(async () => {
        await i18next.changeLanguage("de");
        worker.use(http.get("/data/capability", () => HttpResponse.json([])));
    });

    afterEach(() => unmount());

    it("tells the state of the home in one sentence", async () => {
        show(aHome([climate("a", "Wohnzimmer", 20.8, 21.5), climate("b", "Bad", 21.2, 21), plug("PC", true), plug("Radio", true)]));
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Eine Heizung läuft, 2 Geräte sind an.");
    });

    it("says so when nothing is on", async () => {
        show(aHome([climate("a", "Wohnzimmer", 22, 21), plug("PC", false)]));
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Keine Heizung läuft, kein Gerät ist an.");
    });

    it("shows every room with its climate and leads to it", async () => {
        show(aHome([climate("a", "Bad", 21.2, 21, 75)]));
        await expect.element(page.getByText("21,2°")).toBeInTheDocument();
        await expect.element(page.getByText("75 %, bitte lüften")).toBeInTheDocument();
        await userEvent.click(page.getByRole("link", {name: "Bad"}));
        await expect.element(page.getByTestId("address")).toHaveTextContent("/rooms/Bad");
    });

    it("sends several taps on plus as one temperature", async () => {
        const sent: unknown[] = [];
        worker.use(http.post("/action", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({});
        }));
        show(aHome([climate("a", "Bad", 21, 21)]));
        const warmer = page.getByRole("button", {name: "Bad wärmer"});
        await userEvent.click(warmer);
        await userEvent.click(warmer);
        await expect.element(page.getByText("Soll 22,0°")).toBeInTheDocument();
        await expect.poll(() => sent).toHaveLength(1);
        expect(sent[0]).toMatchObject({target: "/capability/a-setpointTemperature", namespace: "core.RWE", params: {setpointTemperature: {value: 22}}});
        await expect.element(page.getByText("Heizt")).toBeInTheDocument();
    });

    it("shows a switch as switched at once, before the controller has answered", async () => {
        let answer: () => void = () => undefined;
        const answered = new Promise<void>((resolve) => {
            answer = resolve;
        });
        worker.use(http.post("/action", async () => {
            await answered;
            return HttpResponse.json({});
        }));
        show(aHome([plug("PC", false)]));
        const pc = page.getByRole("switch", {name: "PC schalten"});
        await userEvent.click(pc);
        await expect.element(pc).toBeChecked();
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Kein Gerät ist an.");

        answer();
        await expect.element(page.getByRole("heading", {level: 1})).toHaveTextContent("Ein Gerät ist an.");
        await expect.element(pc).toBeChecked();
    });

    it("goes back and says so when the controller refuses", async () => {
        worker.use(http.post("/action", () => new HttpResponse("no", {status: 502})));
        show(aHome([plug("PC", false)]));
        const pc = page.getByRole("switch", {name: "PC schalten"});
        await userEvent.click(pc);
        await expect.element(page.getByText("Schalten fehlgeschlagen")).toBeInTheDocument();
        await expect.element(pc).not.toBeChecked();
    });

    it("puts the most urgent problem on top and leads to the device", async () => {
        show(aHome([
            aDevice("weak", "WDS", {name: "Haustür", room: "Flur", states: {isOpen: false}, state: {isBatteryLow: true}}),
            aDevice("gone", "RST", {name: "Heizkörper", room: "Wintergarten", state: {isReachable: false}})
        ]));
        const banner = page.getByRole("region", {name: "Problem"});
        await expect.element(banner).toMatchTextContent("Heizkörper, Wintergarten: Nicht erreichbar.");
        await expect.element(banner).toMatchTextContent("Ein weiteres Gerät braucht Aufmerksamkeit.");
        await userEvent.click(banner.getByRole("link"));
        await expect.element(page.getByTestId("address")).toHaveTextContent("/devices?selected=gone");
    });

    it("starts a scenario that was put on the home page", async () => {
        const started: unknown[] = [];
        worker.use(http.post("/interaction/:id/trigger", ({params}) => {
            started.push(params.id);
            return HttpResponse.json({});
        }));
        const scenario = {id: "s1", name: "Alles aus", rules: [], tags: {homeScreenVisible: "true"}} as unknown as Interaction;
        show(aHome([], {interactions: [scenario]}));
        await userEvent.click(page.getByRole("button", {name: "Alles aus"}));
        await expect.element(page.getByRole("button", {name: "Alles aus"})).toMatchTextContent("Ausgeführt");
        expect(started).toEqual(["s1"]);
    });

    it("draws the course of the day only where there is one", async () => {
        worker.use(http.get("/data/capability", ({request}) => {
            const known = new URL(request.url).searchParams.get("entityId") === "RWE.VRCC.sn-a.RoomTemperature";
            const row = (hour: string, dataValue: string) => ({eventType: "StateChanged", eventTime: `2026-12-21T${hour}:00:00Z`, dataName: "x", dataValue, entityId: "e"});
            return HttpResponse.json(known ? [row("12", "21"), row("10", "19")] : []);
        }));
        show(aHome([climate("a", "Bad", 21, 21), climate("b", "Büro", 21, 21)]));
        await expect.element(page.getByRole("img", {name: "Temperatur der letzten 24 Stunden"})).toBeInTheDocument();
        expect(page.getByRole("img").elements()).toHaveLength(1);
    });

    it("helps on in an empty home", async () => {
        show(aHome([]));
        await expect.element(page.getByText("Willkommen zu Hause")).toBeInTheDocument();
        await expect.element(page.getByRole("link", {name: /Gerät hinzufügen/})).toHaveAttribute("href", "/devices/add");
    });
});
