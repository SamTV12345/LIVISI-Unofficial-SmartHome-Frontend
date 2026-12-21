import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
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
  devices: { shc: { id: "shc", type: "SHCA", product: "core.RWE", config: { name: "SHC" } } },
  locations: [{ id: "room-1", config: { name: "Wohnzimmer" }, devices: [] }],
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

const emit = (message: ReturnType<typeof event>) => act(() => publishSocketMessage(message as never));

describe("AddDevicePage", () => {
  const actions: Record<string, unknown>[] = [];
  const saved: Record<string, unknown>[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    actions.length = 0;
    saved.length = 0;
    worker.use(
      http.get("/api/all", () => HttpResponse.json(allThings)),
      http.post("/action", async ({ request }) => {
        actions.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      }),
      http.post("/device", async ({ request }) => {
        saved.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      }),
      http.put("/device/:id", async ({ request }) => {
        saved.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <AddDevicePage />
        </MemoryRouter>
      </TestProviders>
    );
    // The search starts on its own, like in the original app.
    await expect.poll(() => actions.length).toBe(1);
  });

  afterEach(async () => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    // Unmounting a page whose search is still running sends a "stop" action (see
    // useDeviceDiscovery's cleanup effect); that request is still in flight here and
    // would otherwise land during the next test's beforeEach, after it has reset
    // `actions` and while it is waiting for exactly its own one action. Let it settle
    // first so it cannot leak into the next test.
    await new Promise((resolve) => setTimeout(resolve, 50));
  });

  it("searches on its own, lists what the controller finds, adds it with name and room and waits for the confirmation", async () => {
    expect(actions[0]).toMatchObject({ type: "ActivateDeviceDiscovery", target: "/device/shc", namespace: "core.RWE" });

    await emit(event("DeviceDiscoveryStatusChanged", { properties: { active: true } }));
    await expect.element(page.getByText("The controller is searching for devices …")).toBeInTheDocument();
    await emit(event("DeviceFound", { data: { id: "new-1", serialNumber: "S1", type: "PSS", manufacturer: "RWE", config: {} } }));

    await userEvent.click(page.getByText("RWE · PSS · S1"));
    await userEvent.fill(page.getByLabelText("Name"), "Stehlampe");
    await userEvent.click(page.getByRole("button", { name: "Save device" }));

    await expect.poll(() => saved.length).toBe(1);
    expect(saved[0]).toMatchObject({ id: "new-1", serialNumber: "S1", location: "/location/room-1", config: { name: "Stehlampe" } });
    await expect.element(page.getByText("The device is being included …")).toBeInTheDocument();

    await emit(event("ConfigurationChanged", { data: { devices: [{ id: "new-1" }] } }));
    await expect.element(page.getByText("The device was added.")).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: "Add another device" })).toBeInTheDocument();
  });

  it("does not offer the controller's internal state variable", async () => {
    await emit(event("DeviceFound", { data: { id: "var-1", serialNumber: "V1", type: "VariableActuator", product: "VariableActuator.RWE", manufacturer: "RWE" } }));
    await emit(event("DeviceFound", { data: { id: "new-3", serialNumber: "S3", type: "PSS", manufacturer: "RWE" } }));
    await expect.element(page.getByText("RWE · PSS · S3")).toBeInTheDocument();
    await expect.element(page.getByText("RWE · VariableActuator · V1")).not.toBeInTheDocument();
  });

  it("tells the user when the controller cannot include the device", async () => {
    await emit(event("DeviceFound", { data: { id: "new-2", serialNumber: "S2", type: "PSS", manufacturer: "RWE" } }));
    await userEvent.click(page.getByText("RWE · PSS · S2"));
    await userEvent.fill(page.getByLabelText("Name"), "Lampe");
    await userEvent.click(page.getByRole("button", { name: "Save device" }));
    await expect.poll(() => saved.length).toBe(1);
    await expect.element(page.getByText("The device is being included …")).toBeInTheDocument();

    await emit(event("StateChanged", { source: "/device/new-2", properties: { deviceInclusionState: "InclusionFailed" } }));
    await expect.element(page.getByText(/could not be included\. Please start the search again/)).toBeInTheDocument();
  });

  it("shows a failure the controller reports during the search", async () => {
    await emit(event("DeviceDiscoveryFailure", { properties: { failureCode: "MaximumNumberOfDevicesReached", type: "PSS", manufacturer: "RWE" } }));
    await expect.element(page.getByText("RWE PSS could not be included (MaximumNumberOfDevicesReached).")).toBeInTheDocument();
  });
});
