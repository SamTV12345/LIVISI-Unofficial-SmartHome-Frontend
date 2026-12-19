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
    worker.use(http.get("/device-keys", () => HttpResponse.json({ devices: [{ serialNo: "111111111111", sgtin: "AAAA" }] })));
    renderPage();

    await expect.element(page.getByText("111111111111")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("secret-key");
  });

  it("uploads the chosen list as it is and says how many devices were stored", async () => {
    let devices: { serialNo: string; sgtin: string }[] = [];
    let sent = "";
    worker.use(
      http.get("/device-keys", () => HttpResponse.json({ devices })),
      http.put("/device-keys", async ({ request }) => {
        sent = await request.text();
        devices = [{ serialNo: "222222222222", sgtin: "BBBB" }];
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
      http.get("/device-keys", () => HttpResponse.json({ devices: [] })),
      http.put("/device-keys", () => new HttpResponse("Line 3 does not have three columns", { status: 400 }))
    );
    renderPage();
    await expect.element(page.getByText("No keys are stored yet.")).toBeInTheDocument();

    await userEvent.upload(page.getByLabelText("Choose the CSV file with the device keys"), new File(["x"], "keys.csv", { type: "text/csv" }));

    await expect.element(page.getByText("The list was not stored: Line 3 does not have three columns")).toBeInTheDocument();
  });
});
