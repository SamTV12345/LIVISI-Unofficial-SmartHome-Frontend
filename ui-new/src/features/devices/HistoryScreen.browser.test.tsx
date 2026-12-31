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

const show = () => {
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
            http.get("/history", ({request}) => {
                const query = new URL(request.url).searchParams;
                asked.push(`${query.get("capability")} ${query.get("property")}`);
                return HttpResponse.json([{time: "2026-12-21T10:00:00Z", value: 48}, {time: "2026-12-21T11:00:00Z", value: 52}]);
            })
        );
        show();

        await expect.element(page.getByRole("combobox", {name: "Messwert"})).toHaveValue("RoomTemperature");
        await userEvent.selectOptions(page.getByRole("combobox", {name: "Messwert"}), "RoomHumidity");
        await expect.poll(() => asked).toEqual(["t temperature", "h humidity"]);
        await expect.poll(() => document.querySelector(".apexcharts-yaxis")?.textContent).toContain("%");
    });

    it("compares a year with the one before, once there is one", async () => {
        const lastYear = new Date().getFullYear() - 1;
        worker.use(
            http.get("/api/all", () => HttpResponse.json(allThings)),
            http.get("/history", ({request}) => {
                const end = new URL(request.url).searchParams.get("end") ?? "";
                const value = new Date(end).getFullYear() <= lastYear ? 18 : 21;
                return HttpResponse.json([{time: new Date(Date.parse(end) - 86_400_000).toISOString(), value}, {time: end, value}]);
            })
        );
        show();
        const compare = page.getByRole("checkbox", {name: "Mit dem Vorjahr vergleichen"});
        await expect.element(page.getByRole("button", {name: "1 Jahr"})).toBeInTheDocument();
        await expect.element(compare).not.toBeInTheDocument();
        await userEvent.click(page.getByRole("button", {name: "1 Jahr"}));
        await userEvent.click(compare);
        await expect.poll(() => [...document.querySelectorAll(".apexcharts-legend-text")].map((entry) => entry.textContent)).toEqual(["Ist-Temperatur", "Vorjahr"]);
    });
});
