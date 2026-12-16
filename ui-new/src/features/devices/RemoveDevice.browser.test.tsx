import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { RemoveDevice } from "@/features/devices/RemoveDevice";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

describe("RemoveDevice", () => {
  const deleted: string[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    deleted.length = 0;
    worker.use(
      http.get("/api/all", () => HttpResponse.json({ devices: {}, locations: [], capabilities: {}, messages: [], interactions: [], status: {} })),
      http.delete("/device/:id", ({ params }) => {
        deleted.push(String(params.id));
        return HttpResponse.json({});
      })
    );
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter initialEntries={["/devices/d1"]}>
          <Routes>
            <Route path="/devices/d1" element={<RemoveDevice deviceId="d1" />} />
            <Route path="/devices" element={<div>Device list</div>} />
          </Routes>
        </MemoryRouter>
      </TestProviders>
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("deletes nothing before the second confirmation", async () => {
    await userEvent.click(page.getByRole("button", { name: "Remove device" }));
    await expect.element(page.getByText(/This cannot be undone/)).toBeInTheDocument();
    await userEvent.click(page.getByRole("button", { name: "Cancel" }));
    await expect.element(page.getByRole("button", { name: "Remove device" })).toBeInTheDocument();
    expect(deleted).toEqual([]);
  });

  it("removes the device after the confirmation and goes back to the list", async () => {
    await userEvent.click(page.getByRole("button", { name: "Remove device" }));
    await userEvent.click(page.getByRole("button", { name: "Remove permanently" }));
    await expect.element(page.getByText("Device list")).toBeInTheDocument();
    expect(deleted).toEqual(["d1"]);
  });
});
