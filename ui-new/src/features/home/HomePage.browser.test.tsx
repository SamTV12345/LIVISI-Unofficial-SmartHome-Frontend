import "@/index.css";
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

const area = (name: string) => page.getByRole("button", {name: new RegExp(`^${name}`)});

describe("HomePage", () => {
    beforeEach(async () => {
        localStorage.clear();
        await i18next.changeLanguage("de");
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
        await userEvent.click(area("Klima"));
        await expect.element(page.getByText("21,2°", {exact: true})).toBeInTheDocument();
        await expect.element(page.getByText("75 %, bitte lüften")).toBeInTheDocument();
        await userEvent.click(page.getByRole("link", {name: "Bad"}));
        await expect.element(page.getByTestId("address")).toHaveTextContent("/rooms/Bad");
    });

    it("keeps a date and a long name beside each other", async () => {
        show(aHome([aDevice("w", "WDS", {name: "Fenster im Wohnzimmer zur Straße", states: {isOpen: false}, changed: "2025-03-14T08:00:00Z"})]));
        const date = page.getByText("14.03.2025");
        await expect.element(date).toBeInTheDocument();
        const text = page.getByRole("listitem").getByText(/Fenster im Wohnzimmer/);
        // The box of the date can be narrower than what is written in it.
        const written = document.createRange();
        written.selectNodeContents(date.element());
        expect(written.getBoundingClientRect().right).toBeLessThan(text.element().getBoundingClientRect().left);
    });

    it("sends several taps on plus as one temperature", async () => {
        const sent: unknown[] = [];
        worker.use(http.post("/action", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({});
        }));
        show(aHome([climate("a", "Bad", 21, 21)]));
        await userEvent.click(area("Klima"));
        const warmer = page.getByRole("button", {name: "Bad wärmer"});
        await userEvent.click(warmer);
        await userEvent.click(warmer);
        await expect.element(page.getByText("Soll 22,0°")).toBeInTheDocument();
        await expect.poll(() => sent).toHaveLength(1);
        expect(sent[0]).toMatchObject({target: "/capability/a-setpointTemperature", namespace: "core.RWE", params: {setpointTemperature: {value: 22}}});
        await expect.element(page.getByText("Heizt", {exact: true})).toBeInTheDocument();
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
        await userEvent.click(area("Energie"));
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
        await userEvent.click(area("Energie"));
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

    it("tells how things are while the areas are closed", async () => {
        show(aHome([
            climate("a", "Bad", 21.2, 21), climate("b", "Büro", 18, 21), plug("PC", true),
            aDevice("door", "WDS", {name: "Haustür", room: "Flur", states: {isOpen: true}}),
            aDevice("holiday", "VariableActuator", {name: "Urlaub", states: {value: true}})
        ]));
        await expect.element(area("Klima")).toMatchTextContent("18,0° bis 21,2°, eine Heizung läuft");
        await expect.element(area("Türen & Fenster")).toMatchTextContent("Haustür");
        await expect.element(area("Energie")).toMatchTextContent("PC ist an");
        await expect.element(area("Zustände")).toMatchTextContent("Aktiv: Urlaub");
        await expect.element(page.getByRole("switch")).not.toBeInTheDocument();
    });

    it("keeps an area open for the next visit", async () => {
        show(aHome([plug("PC", true)]));
        await userEvent.click(area("Energie"));
        unmount();
        show(aHome([plug("PC", true)]));
        await expect.element(area("Energie")).toHaveAttribute("aria-expanded", "true");
        await expect.element(page.getByRole("switch", {name: "PC schalten"})).toBeInTheDocument();
    });

    it("sets a state of the user's own", async () => {
        const sent: unknown[] = [];
        worker.use(http.post("/action", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({});
        }));
        show(aHome([aDevice("holiday", "VariableActuator", {name: "Urlaub", states: {value: false}})]));
        await userEvent.click(area("Zustände"));
        await userEvent.click(page.getByRole("switch", {name: "Urlaub schalten"}));
        await expect.poll(() => sent).toHaveLength(1);
        expect(sent[0]).toMatchObject({target: "/capability/holiday-value", params: {value: {value: true}}});
    });

    it("helps on in an empty home", async () => {
        show(aHome([]));
        await expect.element(page.getByText("Willkommen zu Hause")).toBeInTheDocument();
        await expect.element(page.getByRole("link", {name: /Gerät hinzufügen/})).toHaveAttribute("href", "/devices/add");
    });
});
