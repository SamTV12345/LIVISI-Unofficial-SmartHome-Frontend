import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { AddLocationForm } from "@/features/settings/locations/AddLocationForm";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

describe("AddLocationForm", () => {
  const created: any[] = [];
  let closed = 0;

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    created.length = 0;
    closed = 0;
    worker.use(
      http.get("/api/all", () => HttpResponse.json({ devices: {}, locations: [], capabilities: {}, messages: [], interactions: [], status: {} })),
      http.post("/location", async ({ request }) => {
        const body = (await request.json()) as any;
        created.push(body);
        return HttpResponse.json({ ...body, id: "new-1" });
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <AddLocationForm onCreated={() => { closed += 1; }} />
        </MemoryRouter>
      </TestProviders>
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("creates a room with the chosen type and closes", async () => {
    await userEvent.fill(page.getByLabelText("Room name"), "  Workshop ");
    await userEvent.selectOptions(page.getByRole("combobox"), "Hobby");
    await userEvent.click(page.getByRole("button", { name: "Create room" }));
    await expect.poll(() => created.length).toBe(1);
    expect(created[0]).toEqual({ id: "", config: { name: "Workshop", type: "Hobby" } });
    await expect.poll(() => closed).toBe(1);
  });

  it("does not create a room without a name", async () => {
    await expect.element(page.getByRole("button", { name: "Create room" })).toBeDisabled();
    expect(created).toEqual([]);
  });
});
