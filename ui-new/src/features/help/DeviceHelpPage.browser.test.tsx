import { page, userEvent } from "vitest/browser";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { createRoot, Root } from "react-dom/client";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { DeviceHelpPage } from "@/features/help/DeviceHelpPage";
import { i18next } from "@/language/i18n";
import { TestProviders } from "@/test/renderWithProviders";

let root: Root | null = null;

const renderPage = async () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/help/devices"]}>
        <Routes>
          <Route path="/help/devices" element={<DeviceHelpPage />} />
          <Route path="/devices/add" element={<div>add page</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
  await expect.element(page.getByLabelText("Search device")).toBeInTheDocument();
};

describe("DeviceHelpPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("lists the devices and opens the reset steps of one", async () => {
    await renderPage();
    await expect.element(page.getByRole("button", { name: "Smoke detector" })).toBeInTheDocument();

    await userEvent.click(page.getByRole("button", { name: "Plug-in adapter", exact: true }));

    await expect.element(page.getByText("Pull the plug-in adapter out of the socket.")).toBeInTheDocument();
    await expect.element(page.getByRole("link", { name: "Add device" })).toBeInTheDocument();
  });

  it("narrows the list by the search text and says so when nothing matches", async () => {
    await renderPage();

    await userEvent.fill(page.getByLabelText("Search device"), "WDS");
    await expect.element(page.getByRole("button", { name: "Door/window contact" })).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: "Smoke detector" })).not.toBeInTheDocument();

    await userEvent.fill(page.getByLabelText("Search device"), "coffee machine");
    await expect.element(page.getByText(/No device found/)).toBeInTheDocument();
  });

  it("does not offer to add a device again after the central unit is reset, and warns for a general method", async () => {
    await renderPage();

    await userEvent.fill(page.getByLabelText("Search device"), "Central unit 2.0");
    await userEvent.click(page.getByRole("button", { name: "Central unit 2.0" }));
    await expect.element(page.getByText(/Hold the PAIR button/)).toBeInTheDocument();
    await expect.element(page.getByRole("link", { name: "Add device" })).not.toBeInTheDocument();

    await userEvent.fill(page.getByLabelText("Search device"), "dimmer");
    await userEvent.click(page.getByRole("button", { name: /Dimmer/ }));
    await expect.element(page.getByText(/no instructions for exactly this model/)).toBeInTheDocument();
  });
});
