import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { DeviceKeysPage } from "@/features/settings/keys/DeviceKeysPage";
import { queryClient } from "@/app/queryClient";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import type { components } from "@/lib/api/schema";

type Overview = components["schemas"]["DeviceKeysDoc"];
type StoredKey = components["schemas"]["DeviceKeyDoc"];

const overview = (devices: StoredKey[], rest: Partial<Overview> = {}): Overview => ({ devices, missing: [], homeKnown: true, ...rest });

const paired = (name: string, serialNo: string, room: string | null = null) => ({ id: serialNo, name, room, type: "PSS", serialNo });

let root: Root | null = null;

const renderPage = () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/settings/keys"]}>
        <Routes>
          <Route path="/settings/keys" element={<DeviceKeysPage />} />
          <Route path="/settings" element={<div>Settings Route</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

describe("DeviceKeysPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    queryClient.clear();
  });

  it("lists the devices a key is stored for and never shows a key", async () => {
    worker.use(http.get("/device-keys", () => HttpResponse.json(overview([{ serialNo: "111111111111", sgtin: "AAAA", device: null }]))));
    renderPage();

    await expect.element(page.getByText("111111111111")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("secret-key");
  });

  it("names the device of each key, the keys without a device and the devices without a key", async () => {
    const keys = [
      { serialNo: "111", sgtin: "AAAA", device: paired("Desk lamp", "111", "Office") },
      { serialNo: "222", sgtin: "BBBB", device: null }
    ];
    const missing = [paired("Radiator", "333", "Kitchen")];
    worker.use(http.get("/device-keys", () => HttpResponse.json(overview(keys, { missing }))));
    renderPage();

    await expect.element(page.getByText("Desk lamp · Office")).toBeInTheDocument();
    await expect.element(page.getByText("No paired device")).toBeInTheDocument();
    await expect.element(page.getByText("One key is missing")).toBeInTheDocument();
    await expect.element(page.getByText("Radiator · Kitchen")).toBeInTheDocument();
  });

  it("says so when no key is missing", async () => {
    const keys = [{ serialNo: "111", sgtin: "AAAA", device: paired("Desk lamp", "111") }];
    worker.use(http.get("/device-keys", () => HttpResponse.json(overview(keys))));
    renderPage();
    await expect.element(page.getByText("Every paired radio device has a key.")).toBeInTheDocument();
  });

  it("claims nothing about missing devices while the home is not known", async () => {
    const keys = [{ serialNo: "111", sgtin: "AAAA", device: null }];
    worker.use(http.get("/device-keys", () => HttpResponse.json(overview(keys, { homeKnown: false }))));
    renderPage();
    await expect.element(page.getByText(/not known right now/)).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("No paired device");
    expect(document.body.textContent).not.toContain("Every paired radio device");
  });

  it("uploads the chosen list as it is and says how many devices were stored", async () => {
    let devices: StoredKey[] = [];
    let sent = "";
    worker.use(
      http.get("/device-keys", () => HttpResponse.json(overview(devices))),
      http.put("/device-keys", async ({ request }) => {
        sent = await request.text();
        devices = [{ serialNo: "222222222222", sgtin: "BBBB", device: null }];
        return HttpResponse.json({ stored: 1 });
      })
    );
    renderPage();
    await expect.element(page.getByText("No keys are stored yet.")).toBeInTheDocument();

    const list = "SGTIN,SerialNo,Key\nBBBB,222222222222,secret-key\n";
    await userEvent.upload(
      page.getByLabelText("Choose the CSV file with the device keys"),
      new File([list], "keys.csv", { type: "text/csv" })
    );

    await expect.element(page.getByText("Stored: 1")).toBeInTheDocument();
    await expect.element(page.getByText("222222222222")).toBeInTheDocument();
    expect(sent).toBe(list);
  });

  it("shows why a list was refused", async () => {
    worker.use(
      http.get("/device-keys", () => HttpResponse.json(overview([]))),
      http.put("/device-keys", () => new HttpResponse("Line 3 does not have three columns", { status: 400 }))
    );
    renderPage();
    await expect.element(page.getByText("No keys are stored yet.")).toBeInTheDocument();

    await userEvent.upload(page.getByLabelText("Choose the CSV file with the device keys"), new File(["x"], "keys.csv", { type: "text/csv" }));

    await expect.element(page.getByText("The list was not stored: Line 3 does not have three columns")).toBeInTheDocument();
  });
});
