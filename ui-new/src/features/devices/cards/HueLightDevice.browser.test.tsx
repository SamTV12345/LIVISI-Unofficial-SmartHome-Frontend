import { page } from "vitest/browser";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { createRoot, Root } from "react-dom/client";
import { MemoryRouter } from "react-router-dom";
import { DeviceDecider } from "@/features/devices/DeviceDecider";
import { i18next } from "@/language/i18n";
import { TestProviders } from "@/test/renderWithProviders";
import type { Device } from "@/models/Device";

let root: Root | null = null;

const hueLight = (type: string, capabilityState: unknown): Device =>
  ({
    id: "hue-1",
    type,
    manufacturer: "Philips",
    product: "Hue.Philips",
    config: { name: "Lampe Carport", friendlyName: "Carport" },
    locationData: { config: { name: "Carport" } },
    capabilityState
  }) as unknown as Device;

const render = async (device: Device) => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter>
        <DeviceDecider device={device} />
      </MemoryRouter>
    </TestProviders>
  );
  await expect.element(page.getByText("Lampe Carport")).toBeInTheDocument();
};

describe("Hue light card", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("de");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it.each(["OnOffLight", "DimmableLight", "ColorTemperatureLight", "ExtendedColorLight"])("shows a %s", async (type) => {
    await render(hueLight(type, []));
    await expect.element(page.getByText("Noch keine Werte gemeldet")).toBeInTheDocument();
  });

  it("shows the reported values and the room", async () => {
    await render(
      hueLight("ExtendedColorLight", [
        { id: "a", state: { brightness: { value: 80 } } },
        { id: "b", state: { colorTemperature: { value: 300 } } }
      ])
    );
    await expect.element(page.getByText("Carport", { exact: true })).toBeInTheDocument();
    await expect.element(page.getByText("Helligkeit")).toBeInTheDocument();
    await expect.element(page.getByText("80")).toBeInTheDocument();
    await expect.element(page.getByText("Farbtemperatur")).toBeInTheDocument();
  });
});
