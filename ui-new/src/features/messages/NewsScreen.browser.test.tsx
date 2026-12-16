import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { NewsScreen } from "@/features/messages/NewsScreen";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

describe("NewsScreen actions", () => {
  const deleted: string[] = [];
  const read: string[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    deleted.length = 0;
    read.length = 0;
    worker.use(
      http.get("/message", () =>
        HttpResponse.json([
          { id: "m1", type: "core.RWE.x.DeviceLowBattery", timestamp: "2026-01-02T10:00:00Z", read: false, devices: [], properties: {} },
          { id: "m2", type: "core.RWE.x.DeviceLowBattery", timestamp: "2026-01-01T10:00:00Z", read: true, devices: [], properties: {} }
        ])
      ),
      http.get("/message-templates", () => HttpResponse.json([])),
      http.put("/message/:id", ({ params }) => {
        read.push(String(params.id));
        return HttpResponse.json({});
      }),
      http.delete("/message/:id", ({ params }) => {
        deleted.push(String(params.id));
        return HttpResponse.json({});
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <NewsScreen />
        </MemoryRouter>
      </TestProviders>
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("marks only the unread messages as read", async () => {
    await userEvent.click(page.getByRole("button", { name: "Mark all as read" }));
    await expect.poll(() => read).toEqual(["m1"]);
    expect(deleted).toEqual([]);
  });

  it("deletes nothing before the confirmation, then everything", async () => {
    await userEvent.click(page.getByRole("button", { name: "Delete all" }));
    expect(deleted).toEqual([]);
    await userEvent.click(page.getByRole("button", { name: "Yes, delete" }));
    await expect.poll(() => [...deleted].sort()).toEqual(["m1", "m2"]);
    await expect.element(page.getByText(/no messages|None/i)).toBeInTheDocument();
  });
});
