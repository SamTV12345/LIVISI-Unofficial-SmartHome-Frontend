import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {createRoot, type Root} from "react-dom/client";
import {MemoryRouter} from "react-router-dom";
import {afterEach, beforeEach, expect, it} from "vitest";
import {MqttPage} from "@/features/settings/mqtt/MqttPage";
import {i18next} from "@/language/i18n";
import {worker} from "@/test/msw/browser";
import {TestProviders} from "@/test/renderWithProviders";

let root: Root | null = null;
const broker = {host: "broker.lan", port: 1883, tls: false, username: "sam", hasPassword: true, connected: false, error: "Connection refused"};

beforeEach(async () => {
    await i18next.changeLanguage("de");
    worker.use(http.get("/exposure/mqtt", () => HttpResponse.json({active: true, pairing: null, devices: [
        {id: "climate", name: "Raumklima", room: "Bad", abilities: ["thermostat", "humidity"], reachable: true, selected: true}
    ]})));
    const container = document.body.appendChild(document.createElement("div"));
    root = createRoot(container);
});

afterEach(() => {
    root?.unmount();
    root = null;
});

const show = () => root?.render(<TestProviders><MemoryRouter><MqttPage/></MemoryRouter></TestProviders>);

it("says why there is no connection, and sends a password only when one was typed", async () => {
    const sent: unknown[] = [];
    worker.use(
        http.get("/mqtt/settings", () => HttpResponse.json(broker)),
        http.put("/mqtt/settings", async ({request}) => {
            sent.push(await request.json());
            return HttpResponse.json({...broker, error: null, connected: true});
        })
    );
    show();
    await expect.element(page.getByRole("alert")).toHaveTextContent("Keine Verbindung: Connection refused");
    await expect.element(page.getByRole("checkbox", {name: "Raumklima per MQTT anbieten"})).toBeChecked();
    await userEvent.fill(page.getByLabelText("Port"), "8883");
    await userEvent.click(page.getByRole("checkbox", {name: "Verschlüsselt (TLS)"}));
    await userEvent.click(page.getByRole("button", {name: "Speichern"}));
    await expect.element(page.getByText("Verbunden mit broker.lan")).toBeInTheDocument();
    expect(sent).toEqual([{host: "broker.lan", port: 8883, tls: true, username: "sam"}]);
});
