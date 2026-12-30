import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { act } from "react";
import { AddDevicePage } from "@/features/devices/discovery/AddDevicePage";
import { publishSocketMessage } from "@/app/realtime/socketMessages";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

const allThings = {
  devices: {
    shc: { id: "shc", type: "SHCA", product: "core.RWE", config: { name: "SHC" } },
    climate: { id: "climate", type: "VRCC", location: "/location/room-2", config: { name: "Climate" } }
  },
  locations: [
    { id: "room-1", config: { name: "Wohnzimmer" }, devices: [] },
    { id: "room-2", config: { name: "Bad" }, devices: [] }
  ],
  capabilities: {},
  messages: [],
  interactions: [],
  status: {}
};

const event = (type: string, extra: Record<string, unknown>) => ({
  type,
  namespace: "core.RWE",
  source: "/device/shc",
  timestamp: "2026-01-01T00:00:00Z",
  ...extra
});

const found = (type: string, id = "new-1", serialNumber = "S1") =>
  event("DeviceFound", { data: { id, serialNumber, type, product: "CosipDevices.RWE", version: "1.0", manufacturer: "RWE", config: {} } });

const emit = (message: ReturnType<typeof event>) => act(() => publishSocketMessage(message as never));

const click = (name: string) => userEvent.click(page.getByRole("button", { name }));

describe("AddDevicePage", () => {
  const actions: string[] = [];
  let controllers = 0;
  let controllerId = "";
  const home = () => ({ ...allThings, devices: { ...allThings.devices, shc: { ...allThings.devices.shc, id: controllerId } } });
  const saved: Record<string, unknown>[] = [];
  const rooms: Record<string, unknown>[] = [];

  const render = async (path = "/devices/add") => {
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter initialEntries={[path]}>
          <Routes>
            <Route path="/devices" element={<div>device list</div>} />
            <Route path="/devices/add" element={<AddDevicePage />} />
            <Route path="/devices/add/:deviceId/search" element={<AddDevicePage />} />
          </Routes>
        </MemoryRouter>
      </TestProviders>
    );
    // The search starts on its own, like in the original app. The first test also waits for the page's
    // own files here, which takes longer than the usual second on a busy machine.
    await expect.poll(() => actions, { timeout: 10_000 }).toEqual(["ActivateDeviceDiscovery"]);
  };

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    actions.length = 0;
    // Leaving the page ends the search, and that request may only arrive during the next test. With a
    // controller of its own each test counts only what belongs to it.
    controllerId = `shc-${++controllers}`;
    saved.length = 0;
    rooms.length = 0;
    worker.use(
      http.get("/api/all", () => HttpResponse.json(home())),
      http.post("/action", async ({ request }) => {
        const { type, target } = (await request.json()) as { type: string; target: string };
        if (target === `/device/${controllerId}`) actions.push(type);
        return HttpResponse.json({});
      }),
      http.post("/location", async ({ request }) => {
        rooms.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      }),
      http.post("/device", async ({ request }) => {
        saved.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      })
    );
  });

  afterEach(async () => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("adds a pluggable switch in the steps of the original app: room, use, name, including, finished", async () => {
    await render();
    await expect.element(page.getByText("Searching for new devices…")).toBeInTheDocument();
    await emit(found("PSS"));

    await userEvent.click(page.getByText("Pluggable switch (interior)"));
    await expect.poll(() => actions).toEqual(["ActivateDeviceDiscovery", "DeactivateDeviceDiscovery"]);

    await expect.element(page.getByText("Where is your device?")).toBeInTheDocument();
    await click("Wohnzimmer");
    await expect.element(page.getByText("What device type do you want to add?")).toBeInTheDocument();
    await click("Lighting");
    await click("Standard lamp");
    await expect.element(page.getByRole("textbox")).toHaveValue("Standard lamp");
    await userEvent.fill(page.getByRole("textbox"), "Stehlampe");
    await click("OK");

    await expect.element(page.getByText("Including device …")).toBeInTheDocument();
    await expect.poll(() => saved.length).toBe(1);
    expect(saved[0]).toMatchObject({
      id: "new-1", serialNumber: "S1", location: "/location/room-1", config: { name: "Stehlampe" },
      tags: { type: "TFloorLightId", typeCategory: "TCLightId" }
    });

    await emit(event("ConfigurationChanged", { data: { devices: [{ id: "new-1" }] } }));
    await expect.element(page.getByRole("heading", { name: "Successful" })).toBeInTheDocument();
    await expect.element(page.getByText("Lighting")).toBeInTheDocument();
    await click("Add more devices");
    await expect.poll(() => actions.at(-1)).toBe("ActivateDeviceDiscovery");
  });

  it("tells after saving a window contact to open and close the window", async () => {
    await render();
    await emit(found("WDS"));
    await userEvent.click(page.getByText("S1", { exact: false }));
    await click("Wohnzimmer");
    await userEvent.click(page.getByRole("button", { name: /window/i }).first());
    await userEvent.click(page.getByRole("button", { name: /^window$/i }).last());
    await click("OK");
    await expect.poll(() => saved.length).toBe(1);
    await emit(event("ConfigurationChanged", { data: { devices: [{ id: "new-1" }] } }));
    await expect.element(page.getByText(/Open and close the window or door/)).toBeInTheDocument();
    await click("Next");
    await expect.element(page.getByRole("heading", { name: "Successful" })).toBeInTheDocument();
  });

  it("goes back step by step, explains the group of a room with climate control and creates a new room", async () => {
    await render();
    await emit(found("RST2"));
    await userEvent.click(page.getByText("S1", { exact: false }));
    await click("Bad");
    await expect.element(page.getByText("Devices grouped")).toBeInTheDocument();
    await click("Back");
    await click("Add locations");
    await click("Kitchen");
    await click("OK");
    await expect.poll(() => rooms.length).toBe(1);
    expect(rooms[0]).toMatchObject({ config: { name: "Kitchen", type: "Kitchen" } });
    await expect.element(page.getByText("Give the device a name of your choice.")).toBeInTheDocument();
    await click("OK");
    await expect.poll(() => saved.length).toBe(1);
    expect(saved[0]).toMatchObject({ location: `/location/${String(rooms[0].id)}`, tags: { type: "TRadiatorThermostateIdTag", typeCategory: "TCHeatingId" } });
  });

  it("leads back to a fresh search when the controller cannot include the device", async () => {
    worker.use(http.post("/device", () => HttpResponse.text('Adding the device failed: {"errorcode":3005}', { status: 502 })));
    await render();
    await emit(found("RST2"));
    await userEvent.click(page.getByText("S1", { exact: false }));
    await click("Wohnzimmer");
    await click("OK");
    await expect.element(page.getByText("Addition failed")).toBeInTheDocument();
    await expect.element(page.getByText(/maximum number of devices of this type/)).toBeInTheDocument();
    await click("OK");
    await expect.element(page.getByText("Searching for new devices…")).toBeInTheDocument();
    await expect.element(page.getByText("S1", { exact: false })).not.toBeInTheDocument();
  });

  it("lists only devices of the picked type and asks before it cancels that search", async () => {
    await render("/devices/add/CosipDevices.RWE.PSS.1.0/search");
    await emit(found("WDS", "other", "S2"));
    await emit(found("PSS"));
    await expect.element(page.getByText("S1", { exact: false })).toBeInTheDocument();
    await expect.element(page.getByText("S2", { exact: false })).not.toBeInTheDocument();
    await click("Back");
    await click("Yes, cancel");
    await expect.element(page.getByText("device list")).toBeInTheDocument();
  });

  it("reports the controller missing and does not search when none is present", async () => {
    // Without a controller device (type SHCA) the UI has no central to search through. The
    // standalone gateway must present itself as that controller; this guards the symptom when it
    // does not.
    const withoutController = { ...allThings, devices: { climate: allThings.devices.climate } };
    worker.use(http.get("/api/all", () => HttpResponse.json(withoutController)));

    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter initialEntries={["/devices/add"]}>
          <Routes>
            <Route path="/devices" element={<div>device list</div>} />
            <Route path="/devices/add" element={<AddDevicePage />} />
          </Routes>
        </MemoryRouter>
      </TestProviders>
    );

    await expect.element(page.getByText("The controller was not found – searching is not possible.")).toBeInTheDocument();
    // The search must not start without a controller to run it.
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(actions).toEqual([]);
  });

  it("lists a device found without a type and lets it be added (standalone pairing)", async () => {
    // The standalone gateway announces a paired device with only an id and serial number, no type —
    // exactly what an SHC does not require either. It must still be listed and addable.
    await render();
    await emit(event("DeviceFound", { data: { id: "3311cf", serialNumber: "SGTIN-A" } }));

    await expect.element(page.getByText("SGTIN-A", { exact: false })).toBeInTheDocument();
    await userEvent.click(page.getByText("3311cf"));
    // Selecting it leads into the add flow, starting with the room.
    await expect.element(page.getByText("Where is your device?")).toBeInTheDocument();
  });

  it("does not offer the controller's internal state variable and shows a reported failure", async () => {
    await render();
    await emit(event("DeviceFound", { data: { id: "var-1", serialNumber: "V1", type: "VariableActuator", product: "VariableActuator.RWE" } }));
    await emit(found("PSS"));
    await emit(event("DeviceDiscoveryFailure", { properties: { failureCode: "NoDeviceKeyAvailable", type: "PSS", manufacturer: "RWE" } }));
    await expect.element(page.getByText("S1", { exact: false })).toBeInTheDocument();
    await expect.element(page.getByText("V1", { exact: false })).not.toBeInTheDocument();
    await expect.element(page.getByText("RWE PSS could not be included (NoDeviceKeyAvailable).")).toBeInTheDocument();
  });
});
