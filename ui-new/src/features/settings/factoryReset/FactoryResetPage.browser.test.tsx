import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { FactoryResetPage } from "@/features/settings/factoryReset/FactoryResetPage";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

const allThings = {
  devices: { shc: { id: "shc", type: "SHCA", product: "core.RWE", config: { name: "SHC" } } },
  locations: [],
  capabilities: {},
  messages: [],
  interactions: [],
  status: {}
};

describe("FactoryResetPage", () => {
  const actions: Record<string, unknown>[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    actions.length = 0;
    worker.use(
      http.get("/api/all", () => HttpResponse.json(allThings)),
      http.post("/action", async ({ request }) => {
        actions.push((await request.json()) as Record<string, unknown>);
        return HttpResponse.json({});
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <FactoryResetPage />
        </MemoryRouter>
      </TestProviders>
    );
    await expect.element(page.getByRole("button", { name: "Reset controller" })).toBeInTheDocument();
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
    queryClient.clear();
  });

  it("sends nothing until the confirmation word is typed", async () => {
    const button = page.getByRole("button", { name: "Reset controller" });
    await expect.element(button).toBeDisabled();

    await userEvent.fill(page.getByLabelText("Type RESET to confirm"), "rese");
    await expect.element(button).toBeDisabled();
    expect(actions).toHaveLength(0);
  });

  it("sends the reset to the controller like the original app and says that it restarts", async () => {
    await userEvent.fill(page.getByLabelText("Type RESET to confirm"), "reset");
    await page.getByRole("button", { name: "Reset controller" }).click();

    await expect.element(page.getByText("The controller is resetting and restarts. This takes a few minutes.")).toBeInTheDocument();
    expect(actions).toHaveLength(1);
    expect(actions[0]).toMatchObject({ type: "FactoryReset", target: "/device/shc", namespace: "core.RWE" });
    expect(String(actions[0].id)).toMatch(/^[0-9a-f]{32}$/);
  });
});
