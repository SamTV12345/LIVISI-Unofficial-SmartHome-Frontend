import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { SelectDevicePage } from "@/features/devices/wizard/SelectDevicePage";
import { DeviceIntroPage } from "@/features/devices/wizard/DeviceIntroPage";
import { DeviceStepPage } from "@/features/devices/wizard/DeviceStepPage";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

const Where = () => <div data-testid="where">{useLocation().pathname}</div>;

const render = () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/devices/add"]}>
        <Routes>
          <Route path="/devices/add" element={<SelectDevicePage />} />
          <Route path="/devices/add/:deviceId" element={<DeviceIntroPage />} />
          <Route path="/devices/add/:deviceId/step/:step" element={<DeviceStepPage />} />
          <Route path="/devices/add/:deviceId/search" element={<div>search page</div>} />
        </Routes>
        <Where />
      </MemoryRouter>
    </TestProviders>
  );
};

describe("add device wizard", () => {
  const installs: string[] = [];
  let products: unknown[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    installs.length = 0;
    products = [{ type: "CosipDevices.RWE", provisioned: true }];
    worker.use(
      http.get("/product", () => HttpResponse.json(products)),
      http.post("/product/:type/install", ({ params }) => {
        installs.push(String(params.type));
        products = [{ type: "CosipDevices.RWE", provisioned: true }];
        return HttpResponse.json({});
      })
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("walks from the category over the device and the instructions to the search, like the original app", async () => {
    render();
    await expect.element(page.getByText("Select the device category.")).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Pluggable switch" }));
    await expect.element(page.getByText("What device type are you adding?")).toBeInTheDocument();
    await userEvent.click(page.getByText("Pluggable switch (interior)"));

    await expect.element(page.getByText("Switches connected devices on/off")).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Add now" }));

    await expect.element(page.getByText("Simply plug the pluggable switch into a socket.")).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Next" }));
    await expect.element(page.getByText("search page")).toBeInTheDocument();
    expect(installs).toEqual([]);
  });

  it("asks for the driver when the controller does not have it and installs it before adding", async () => {
    products = [];
    render();
    await userEvent.click(page.getByRole("button", { name: "Pluggable switch" }));
    await userEvent.click(page.getByText("Pluggable switch (interior)"));

    await expect.element(page.getByText("To integrate this device, you have to install the driver.")).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Install driver" }));
    await expect.poll(() => installs).toEqual(["CosipDevices.RWE"]);
    await expect.element(page.getByText("Driver successfully installed.")).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Add now" }));
    await expect.element(page.getByText("Simply plug the pluggable switch into a socket.")).toBeInTheDocument();
  });

  it("says that a step of the manufacturer's own plugin is not available instead of skipping it", async () => {
    products = [{ type: "CosipDevices.RWE", provisioned: true }, { type: "ENTR.Yale", provisioned: true }];
    render();
    await userEvent.click(page.getByRole("button", { name: "Door lock" }));
    await userEvent.click(page.getByText("ENTR door lock"));
    await userEvent.click(page.getByRole("button", { name: "Add now" }));
    // A getByRole("alert") + toHaveTextContent locator here reliably hangs for the
    // browser's whole assertion timeout and fails, only when this test runs after the
    // other two in this file (it passes alone); a plain text query for the same content
    // does not. See the pull request description for the investigation.
    await expect.element(page.getByText("CheckListInclusionPage", { exact: false })).toBeInTheDocument();
  });
});
