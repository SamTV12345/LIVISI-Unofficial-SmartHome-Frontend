import {createRoot, type Root} from "react-dom/client";
import {MemoryRouter} from "react-router-dom";
import {http, HttpResponse} from "msw";
import {page, userEvent} from "vitest/browser";
import {afterEach, beforeEach, expect, it} from "vitest";
import {allThingsQueryKey} from "@/app/allThings";
import {queryClient} from "@/app/queryClient";
import {NotificationsPage} from "@/features/notifications/NotificationsPage";
import {i18next} from "@/language/i18n";
import type {components} from "@/lib/api/schema";
import {worker} from "@/test/msw/browser";
import {TestProviders} from "@/test/renderWithProviders";

let root: Root;
let container: HTMLElement;
let sent: {method: string, path: string, body: any}[];

const START: components["schemas"]["NotificationsDoc"] = {
    messages: [{
        id: "m1", name: "Guests", text: "Somebody is here", enabled: true, push: true, sms: false, pause_seconds: 300,
        trigger: {capability: "own", property: "value", operator: "Equal", value: true}
    }],
    push: {public_key: "AAAA", devices: [{id: "d1", name: "Chrome · Android", added_at: "2026-12-25T10:00:00Z"}]},
    sms: {has_api_key: true, sender: "", recipients: ["+49151234567"]}
};

const device = (id: string, name: string, type: string) => ({
    id, type: "X", product: "core.RWE", config: {name}, capabilities: [], capabilityData: [{id: id === "guests" ? "own" : id, type, device: id, config: {name: type}}]
});

const show = (answer: () => Response = () => new HttpResponse(null, {status: 204})) => {
    worker.use(
        http.get("/notifications", () => HttpResponse.json(START)),
        http.all("/notifications/*", async ({request}) => {
            const text = await request.text();
            sent.push({method: request.method, path: new URL(request.url).pathname, body: text ? JSON.parse(text) : undefined});
            return answer();
        })
    );
    root.render(<TestProviders><MemoryRouter><NotificationsPage/></MemoryRouter></TestProviders>);
};

beforeEach(async () => {
    await i18next.changeLanguage("en");
    sent = [];
    queryClient.setQueryData(allThingsQueryKey(), {
        locations: [], interactions: [],
        devices: {guests: device("guests", "Guests at home", "BooleanStateActuator"), climate: device("climate", "Bath", "RoomTemperature")}
    } as never);
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
});

afterEach(() => {
    root.unmount();
    container.remove();
    worker.resetHandlers();
    queryClient.clear();
});

it("creates a message for a room that gets too warm", async () => {
    show();
    await userEvent.click(page.getByRole("button", {name: "New message"}));
    await userEvent.click(page.getByRole("button", {name: "Save"}).first());
    await expect.element(page.getByText("Please enter a headline.")).toBeInTheDocument();
    expect(sent).toEqual([]);

    await userEvent.fill(page.getByRole("textbox", {name: "Headline"}), "Bath");
    await userEvent.fill(page.getByRole("textbox", {name: "Text", exact: true}), "Too warm");
    await userEvent.selectOptions(page.getByRole("combobox", {name: "Trigger"}), "climate");
    await userEvent.fill(page.getByLabelText("Value in °C"), "24.5");
    await userEvent.click(page.getByRole("checkbox", {name: "Text message"}));
    await userEvent.click(page.getByRole("button", {name: "Save"}).first());

    await expect.poll(() => sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({
        method: "PUT",
        body: {name: "Bath", text: "Too warm", push: true, sms: true, enabled: true, trigger: {capability: "climate", property: "temperature", operator: "Greater", value: 24.5}}
    });
    expect(sent[0].path).toBe(`/notifications/messages/${sent[0].body.id}`);
});

it("switches a message off and deletes it only when asked twice", async () => {
    show();
    await userEvent.click(page.getByRole("switch", {name: "Guests"}));
    await expect.poll(() => sent).toHaveLength(1);
    expect(sent[0].body).toEqual({...START.messages[0], enabled: false});

    await userEvent.click(page.getByRole("button", {name: "Edit Guests"}));
    await userEvent.click(page.getByRole("button", {name: "Delete message"}));
    expect(sent).toHaveLength(1);
    await userEvent.click(page.getByRole("button", {name: "Remove permanently"}));
    await expect.poll(() => sent[1]).toMatchObject({method: "DELETE", path: "/notifications/messages/m1"});
});

it("keeps the stored key for SMS unless a new one is typed", async () => {
    show();
    await userEvent.fill(page.getByRole("textbox", {name: /Phone numbers/}), "+49 151 234567, +49 157 1234567");
    await userEvent.click(page.getByRole("button", {name: "Save"}));
    await expect.poll(() => sent[0]?.body).toEqual({api_key: null, sender: "", recipients: ["+49151234567", "+491571234567"]});
});

it("shows what the provider has against a test message", async () => {
    show(() => HttpResponse.json({error: "There is not enough credit left for the SMS."}, {status: 424}));
    await userEvent.click(page.getByRole("button", {name: "Send a test text message"}));
    await expect.element(page.getByText("There is not enough credit left for the SMS.")).toBeInTheDocument();
});

it("removes a device", async () => {
    show();
    await userEvent.click(page.getByRole("button", {name: "Remove Chrome · Android"}));
    await expect.poll(() => sent[0]).toMatchObject({method: "DELETE", path: "/notifications/push/d1"});
});
