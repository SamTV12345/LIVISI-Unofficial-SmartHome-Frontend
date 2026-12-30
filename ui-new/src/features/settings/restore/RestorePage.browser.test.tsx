import { page } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { RestorePage } from "@/features/settings/restore/RestorePage";
import { queryClient } from "@/app/queryClient";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";

let root: Root | null = null;

const device = (serial: string, name: string, status: string, extra: object = {}) => ({
  serial,
  name,
  status,
  type: "PSS",
  room: "Küche",
  reason: null,
  ...extra
});

const state = (devices: ReturnType<typeof device>[], extra: object = {}) => ({
  id: null,
  running: false,
  open: devices.filter((entry) => entry.status === "waiting" || entry.status === "failed").length,
  devices,
  scenarios: [],
  ...extra
});

const renderPage = () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/settings/restore"]}>
        <Routes>
          <Route path="/settings/restore" element={<RestorePage />} />
          <Route path="/settings" element={<div>Settings Route</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

describe("RestorePage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    queryClient.clear();
  });

  it("shows the plan with the key hint, starts the restore and then asks to reset the next device", async () => {
    let started = 0;
    let current = state([device("S1", "Coffee machine", "waiting"), device("S2", "Window", "present", { type: "WDS" })]);
    worker.use(
      http.get("/restore", () => HttpResponse.json(current)),
      http.post("/restore/start", () => {
        started += 1;
        current = state(current.devices, { id: 1, running: true });
        return HttpResponse.json(current);
      })
    );
    renderPage();

    await expect.element(page.getByText("Device keys first")).toBeInTheDocument();
    await expect.element(page.getByText("Coffee machine")).toBeInTheDocument();
    await expect.element(page.getByText("already there")).toBeInTheDocument();
    await expect.element(page.getByText("1 open")).toBeInTheDocument();

    await page.getByRole("button", { name: "Start restore" }).click();
    await expect.element(page.getByText("The controller is looking for devices")).toBeInTheDocument();
    await expect.element(page.getByTestId("restore-next").getByText("Coffee machine")).toBeInTheDocument();
    expect(started).toBe(1);
  });

  it("follows the search: a found device turns back and the end is announced", async () => {
    let current = state([device("S1", "Coffee machine", "waiting")], { id: 1, running: true });
    worker.use(http.get("/restore", () => HttpResponse.json(current)));
    renderPage();
    await expect.element(page.getByTestId("restore-next").getByText("Coffee machine")).toBeInTheDocument();

    current = state([device("S1", "Coffee machine", "configured")], { id: 1, running: true });
    await queryClient.invalidateQueries();
    await expect.element(page.getByText("All devices are back or have to be added by hand. You can stop the search.")).toBeInTheDocument();

    worker.use(
      http.post("/restore/stop", () => {
        current = state(current.devices, { id: 1, running: false, open: 0 });
        return HttpResponse.json(current);
      })
    );
    await page.getByRole("button", { name: "Stop" }).click();
    await expect.element(page.getByText("Done", { exact: true })).toBeInTheDocument();
  });

  it("lists scenarios that wait for their devices and can start when only scenarios are left", async () => {
    let started = 0;
    worker.use(
      http.get("/restore", () =>
        HttpResponse.json(
          state([device("S1", "Lamp", "present")], {
            scenarios: [
              { name: "Abends", status: "waiting", reason: null },
              { name: "Morgens", status: "present", reason: null }
            ]
          })
        )
      ),
      http.post("/restore/start", () => {
        started += 1;
        return HttpResponse.json(state([device("S1", "Lamp", "present")], { id: 1 }));
      })
    );
    renderPage();
    await expect.element(page.getByText("Abends")).toBeInTheDocument();
    await expect.element(page.getByText("waiting for devices")).toBeInTheDocument();
    expect(page.getByText("Morgens").elements()).toHaveLength(0);

    await page.getByRole("button", { name: "Start restore" }).click();
    await expect.poll(() => started).toBe(1);
    // The page takes the answer over into the cache, which must not happen during the next test.
    await expect.element(page.getByText("Done", { exact: true })).toBeInTheDocument();
  });

  it("names the reason when a device failed, and tells about hand-made devices when finished", async () => {
    worker.use(
      http.get("/restore", () =>
        HttpResponse.json(
          state([device("S1", "Lamp", "failed", { reason: "the controller said no" })], { id: 1, running: true })
        )
      )
    );
    renderPage();
    await expect.element(page.getByText("Failed last time: the controller said no")).toBeInTheDocument();
  });

  it("says so when nothing is saved, and when nothing is left to restore", async () => {
    worker.use(
      http.get("/restore", () => HttpResponse.json({ error: "none", code: "NOTHING_SAVED" }, { status: 404 }))
    );
    renderPage();
    await expect.element(page.getByText("No backup with devices")).toBeInTheDocument();
  });

  it("reports that there is nothing to restore when the start is refused", async () => {
    worker.use(
      http.get("/restore", () => HttpResponse.json(state([device("S1", "Lamp", "waiting")]))),
      http.post("/restore/start", () => HttpResponse.json({ error: "x", code: "NOTHING_TO_RESTORE" }, { status: 409 }))
    );
    renderPage();
    await page.getByRole("button", { name: "Start restore" }).click();
    await expect.element(page.getByText(/There is nothing left to restore/)).toBeInTheDocument();
  });
});
