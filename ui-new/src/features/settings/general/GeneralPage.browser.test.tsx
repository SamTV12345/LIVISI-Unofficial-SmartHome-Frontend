import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { GeneralPage } from "@/features/settings/general/GeneralPage";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

describe("GeneralPage", () => {
  const written: any[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    written.length = 0;
    worker.use(
      http.get("/home/setup", () =>
        HttpResponse.json({
          id: "h1",
          config: { name: "Home", country: "DE", postCode: "66359", householdType: "Family", livingArea: 100, numberOfFloors: 2, numberOfPersons: 3, geoLocation: "1,2", futureField: "keep" }
        })
      ),
      http.put("/home/setup", async ({ request }) => {
        written.push(await request.json());
        return HttpResponse.json({});
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <GeneralPage />
        </MemoryRouter>
      </TestProviders>
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("only allows saving after a change and sends the unknown fields back", async () => {
    const save = page.getByRole("button", { name: "Save" });
    await expect.element(page.getByLabelText("Name")).toHaveValue("Home");
    await expect.element(save).toBeDisabled();
    await userEvent.fill(page.getByLabelText("Name"), "Holiday home");
    await userEvent.fill(page.getByLabelText("Living area (m²)"), "80");
    await userEvent.click(save);
    await expect.element(page.getByText("Saved.")).toBeInTheDocument();
    expect(written).toHaveLength(1);
    expect(written[0].config).toMatchObject({ name: "Holiday home", livingArea: 80, numberOfFloors: 2, futureField: "keep" });
  });

  it("does not save a home without a name", async () => {
    await userEvent.fill(page.getByLabelText("Name"), " ");
    await expect.element(page.getByRole("button", { name: "Save" })).toBeDisabled();
    expect(written).toEqual([]);
  });
});
