import {page, userEvent} from "vitest/browser";
import {http, HttpResponse} from "msw";
import {afterEach, beforeEach, describe, expect, it} from "vitest";
import {createRoot, type Root} from "react-dom/client";
import {MemoryRouter, Route, Routes} from "react-router-dom";
import {Suspense} from "react";
import {queryClient} from "@/app/queryClient";
import {HistoryScreen} from "@/features/devices/HistoryScreen";
import {i18next} from "@/language/i18n";
import {worker} from "@/test/msw/browser";
import {TestProviders} from "@/test/renderWithProviders";

let root: Root | null = null;

// As the gateway answers: the capabilities stand apart from the devices.
const allThings = {
    devices: {
        room: {
            id: "room", type: "VRCC", manufacturer: "RWE", serialNumber: "s1", config: {name: "Raumklima"},
            capabilities: ["/capability/t", "/capability/h"],
            capabilityState: [
                {id: "t", state: {temperature: {value: 21.5}}},
                {id: "h", state: {humidity: {value: 50}}}
            ]
        }
    },
    capabilities: [
        {id: "t", type: "RoomTemperature", device: "/device/room", config: {name: "Ist-Temperatur"}},
        {id: "h", type: "RoomHumidity", device: "/device/room", config: {name: "Feuchte"}}
    ],
    locations: []
};

describe("HistoryScreen", () => {
    beforeEach(async () => {
        await i18next.changeLanguage("de");
        queryClient.clear();
    });

    afterEach(() => {
        root?.unmount();
        root = null;
        document.body.innerHTML = "";
    });

    it("offers the measurements of a device and draws the chosen one", async () => {
        const asked: (string | null)[] = [];
        worker.use(
            http.get("/api/all", () => HttpResponse.json(allThings)),
            http.get("/data/capability", ({request}) => {
                asked.push(new URL(request.url).searchParams.get("entityId"));
                return HttpResponse.json([
                    {eventType: "StateChanged", eventTime: "2026-12-21T11:00:00Z", dataName: "x", dataValue: "52", entityId: "e"},
                    {eventType: "StateChanged", eventTime: "2026-12-21T10:00:00Z", dataName: "x", dataValue: "48", entityId: "e"}
                ]);
            })
        );
        const container = document.createElement("div");
        document.body.appendChild(container);
        root = createRoot(container);
        root.render(
            <TestProviders>
                <MemoryRouter initialEntries={["/history/room"]}>
                    <Suspense fallback="…">
                        <Routes><Route path="/history/:deviceId" element={<HistoryScreen/>}/></Routes>
                    </Suspense>
                </MemoryRouter>
            </TestProviders>
        );

        await expect.element(page.getByRole("combobox", {name: "Messwert"})).toHaveValue("RoomTemperature");
        await userEvent.selectOptions(page.getByRole("combobox", {name: "Messwert"}), "RoomHumidity");
        await expect.poll(() => asked).toEqual(["RWE.VRCC.s1.RoomTemperature", "RWE.VRCC.s1.RoomHumidity"]);
        await expect.poll(() => document.querySelector(".apexcharts-yaxis")?.textContent).toContain("%");
    });
});
