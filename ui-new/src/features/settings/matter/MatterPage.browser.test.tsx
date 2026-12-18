import { page } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { MatterPage } from "@/features/settings/matter/MatterPage";
import { queryClient } from "@/app/queryClient";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";

let root: Root | null = null;

const device = (id: string, name: string, selected: boolean, extra: object = {}) => ({
  id,
  name,
  abilities: ["OnOff"],
  reachable: true,
  room: "Wohnzimmer",
  selected,
  ...extra
});

const renderPage = () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/settings/matter"]}>
        <Routes>
          <Route path="/settings/matter" element={<MatterPage />} />
          <Route path="/settings" element={<div>Settings Route</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

describe("MatterPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    queryClient.clear();
  });

  it("lists the devices and shows the pairing code once there is one", async () => {
    worker.use(
      http.get("/exposure/matter", () =>
        HttpResponse.json({
          active: true,
          pairing: { manualCode: "3497-011-2332" },
          devices: [device("plug", "Kitchen plug", true), device("lamp", "Lamp", false, { reachable: false, room: null })]
        })
      )
    );
    renderPage();

    await expect.element(page.getByTestId("matter-pairing-code")).toHaveTextContent("3497-011-2332");
    await expect.element(page.getByRole("checkbox", { name: "Offer Kitchen plug through Matter" })).toBeChecked();
    await expect.element(page.getByRole("checkbox", { name: "Offer Lamp through Matter" })).not.toBeChecked();
    await expect.element(page.getByText("No room · unreachable")).toBeInTheDocument();
  });

  it("asks for a device first when nothing is selected and no code exists", async () => {
    worker.use(
      http.get("/exposure/matter", () =>
        HttpResponse.json({ active: true, pairing: null, devices: [device("plug", "Kitchen plug", false)] })
      )
    );
    renderPage();

    await expect.element(page.getByText("Switch on at least one device first.")).toBeInTheDocument();
    expect(page.getByTestId("matter-pairing-code").elements()).toHaveLength(0);
  });

  it("says that Matter is off and shows no code", async () => {
    worker.use(
      http.get("/exposure/matter", () =>
        HttpResponse.json({ active: false, pairing: null, devices: [device("plug", "Kitchen plug", false)] })
      )
    );
    renderPage();

    await expect.element(page.getByText("Matter is off on this gateway")).toBeInTheDocument();
    expect(page.getByText("Pairing code").elements()).toHaveLength(0);
  });

  it("sends the choice for the device and shows what the gateway then reports", async () => {
    let selected = false;
    const sent: unknown[] = [];
    worker.use(
      http.get("/exposure/matter", () =>
        HttpResponse.json({ active: true, pairing: null, devices: [device("plug", "Kitchen plug", selected)] })
      ),
      http.put("/exposure/matter/plug", async ({ request }) => {
        const body = (await request.json()) as { selected: boolean };
        sent.push(body);
        selected = body.selected;
        return HttpResponse.json(body);
      })
    );
    renderPage();

    const box = page.getByRole("checkbox", { name: "Offer Kitchen plug through Matter" });
    await expect.element(box).not.toBeChecked();
    await box.click();

    await expect.element(box).toBeChecked();
    expect(sent).toEqual([{ selected: true }]);
    await expect.element(page.getByText("The code appears a few seconds after you switch on the first device.")).toBeInTheDocument();
  });

  it("tells the person when the choice could not be saved", async () => {
    worker.use(
      http.get("/exposure/matter", () =>
        HttpResponse.json({ active: true, pairing: null, devices: [device("plug", "Kitchen plug", false)] })
      ),
      http.put("/exposure/matter/plug", () => new HttpResponse(null, { status: 500 }))
    );
    renderPage();

    await page.getByRole("checkbox", { name: "Offer Kitchen plug through Matter" }).click();

    await expect.element(page.getByRole("alert")).toHaveTextContent("The selection could not be saved.");
    await expect.element(page.getByRole("checkbox", { name: "Offer Kitchen plug through Matter" })).not.toBeChecked();
  });
});
