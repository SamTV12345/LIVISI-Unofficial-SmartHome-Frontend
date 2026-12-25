import { page } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { HomeKitPage } from "@/features/settings/homekit/HomeKitPage";
import { queryClient } from "@/app/queryClient";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";

let root: Root | null = null;

const device = (id: string, name: string, selected: boolean, extra: object = {}) => ({
  id,
  name,
  abilities: ["switch"],
  reachable: true,
  room: "Wohnzimmer",
  selected,
  ...extra
});

type Gateway = { active: boolean; code: string | null; devices: ReturnType<typeof device>[] };

/** A gateway that keeps what the page sends, like the real one. */
const gateway = (state: Gateway) => {
  const sent: unknown[] = [];
  worker.use(
    http.get("/exposure/homekit", () =>
      HttpResponse.json({
        active: state.active,
        pairing: state.code ? { manualCode: state.code, qrText: "X-HM://TEST", qrSize: 3, qrModules: "101010101" } : null,
        devices: state.devices
      })
    ),
    http.put("/exposure/homekit", async ({ request }) => {
      const body = (await request.json()) as { enabled: boolean };
      sent.push(body);
      state.active = body.enabled;
      return HttpResponse.json(body);
    }),
    http.put("/exposure/homekit/:id", async ({ params, request }) => {
      const body = (await request.json()) as { selected: boolean };
      sent.push({ id: params.id, ...body });
      const found = state.devices.find((entry) => entry.id === params.id);
      if (found) found.selected = body.selected;
      return HttpResponse.json(body);
    })
  );
  return sent;
};

const renderPage = () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/settings/homekit"]}>
        <Routes>
          <Route path="/settings/homekit" element={<HomeKitPage />} />
          <Route path="/settings" element={<div>Settings Route</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

const box = (name: string) => page.getByRole("checkbox", { name: `Offer ${name} through HomeKit` });

describe("HomeKitPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    queryClient.clear();
  });

  it("guides the first set-up from the devices to the pairing code and on to the overview", async () => {
    const sent = gateway({
      active: true,
      code: null,
      devices: [device("plug", "Kitchen plug", false, { room: "Küche" }), device("lamp", "Lamp", false, { abilities: ["light"] })]
    });
    renderPage();

    const next = page.getByRole("button", { name: "Choose at least one device" });
    await expect.element(next).toBeDisabled();
    await expect.element(page.getByRole("heading", { name: "Küche" })).toBeInTheDocument();

    await box("Kitchen plug").click();
    await expect.element(box("Kitchen plug")).toBeChecked();
    expect(sent).toEqual([{ id: "plug", selected: true }]);
    await page.getByRole("button", { name: "Continue with 1 device(s)" }).click();

    // The gateway has not made the code yet: the page says so and cannot be left.
    await expect.element(page.getByText("The code appears a few seconds after you choose the first device.")).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: "I have connected it" })).toBeDisabled();
  });

  it("shows the code in the pairing step and ends in the overview, with a QR code to scan", async () => {
    gateway({ active: true, code: "349-71-232", devices: [device("plug", "Kitchen plug", false)] });
    renderPage();

    await box("Kitchen plug").click();
    await page.getByRole("button", { name: "Continue with 1 device(s)" }).click();
    await expect.element(page.getByTestId("homekit-pairing-code")).toHaveTextContent("349-71-232");
    await expect.element(page.getByRole("img", { name: "QR code for the Home app" })).toBeInTheDocument();
    await expect.element(page.getByText("Scan the QR code above with the iPhone.")).toBeInTheDocument();

    await page.getByRole("button", { name: "I have connected it" }).click();
    await expect.element(page.getByText(/From now on it is enough to tick devices/)).toBeInTheDocument();
    await page.getByRole("button", { name: "To the overview" }).click();

    await expect.element(page.getByText("Tick a device, done.")).toBeInTheDocument();
    await expect.element(box("Kitchen plug")).toBeChecked();
  });

  it("goes straight to the overview once devices are offered, and can show the code again", async () => {
    gateway({
      active: true,
      code: "349-71-232",
      devices: [device("plug", "Kitchen plug", true), device("lamp", "Lamp", false, { abilities: ["light"], reachable: false, room: null })]
    });
    renderPage();

    await expect.element(page.getByText("Tick a device, done.")).toBeInTheDocument();
    await expect.element(box("Kitchen plug")).toBeChecked();
    await expect.element(box("Lamp")).not.toBeChecked();
    await expect.element(page.getByText("Light · unreachable")).toBeInTheDocument();
    expect(page.getByTestId("homekit-pairing-code").elements()).toHaveLength(0);

    await page.getByRole("button", { name: "Show instructions" }).click();
    await expect.element(page.getByTestId("homekit-pairing-code")).toHaveTextContent("349-71-232");
  });

  it("says that HomeKit is off and offers nothing to choose", async () => {
    gateway({ active: false, code: null, devices: [device("plug", "Kitchen plug", false)] });
    renderPage();

    await expect.element(page.getByRole("switch", { name: "Switch HomeKit on" })).not.toBeChecked();
    expect(page.getByRole("checkbox").elements()).toHaveLength(0);
  });

  it("is switched on and off on the page itself", async () => {
    const sent = gateway({ active: false, code: null, devices: [device("plug", "Kitchen plug", false)] });
    renderPage();

    const power = page.getByRole("switch", { name: "Switch HomeKit on" });
    await power.click();
    // Nothing is offered yet, so the set-up opens.
    await expect.element(box("Kitchen plug")).toBeInTheDocument();
    await expect.element(power).toBeChecked();

    await power.click();
    await expect.element(power).not.toBeChecked();
    expect(page.getByRole("checkbox").elements()).toHaveLength(0);
    expect(sent).toEqual([{ enabled: true }, { enabled: false }]);
  });

  it("says so when it could not be switched", async () => {
    gateway({ active: true, code: null, devices: [device("plug", "Kitchen plug", true)] });
    worker.use(http.put("/exposure/homekit", () => new HttpResponse(null, { status: 500 })));
    renderPage();

    const power = page.getByRole("switch", { name: "Switch HomeKit on" });
    await power.click();
    await expect.element(page.getByText("HomeKit could not be switched.", { exact: true })).toBeInTheDocument();
    await expect.element(power).toBeChecked();
  });

  it("tells the person when a choice could not be saved", async () => {
    gateway({ active: true, code: "349-71-232", devices: [device("plug", "Kitchen plug", true)] });
    worker.use(http.put("/exposure/homekit/plug", () => new HttpResponse(null, { status: 500 })));
    renderPage();

    await box("Kitchen plug").click();

    await expect.element(page.getByText("The selection could not be saved.", { exact: true })).toBeInTheDocument();
    await expect.element(box("Kitchen plug")).toBeChecked();
  });
});
