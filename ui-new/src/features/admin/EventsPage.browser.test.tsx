import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { EventsPage } from "@/features/admin/EventsPage";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;

const deadDelivery = {
  eventSeq: 7,
  eventType: "registry.battery_low",
  eventVersion: 1,
  aggregateId: "device-1",
  payload: { device_id: "device-1" },
  occurredAt: "2024-01-02T00:00:00Z",
  handler: "alerting.notify_on_battery_low",
  status: "dead",
  attempts: 5,
  nextAttemptAt: "2024-01-02T00:10:00Z",
  lastError: "webhook answered 400",
};

const renderEventsPage = async () => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);

  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/settings/events"]}>
        <Routes>
          <Route path="/settings/events" element={<EventsPage />} />
          <Route path="/settings" element={<div>Settings Route</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

describe("EventsPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    worker.use(http.get("/events/unrecognized", () => HttpResponse.json([])));
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("lists the dead deliveries with their error and the counts per status", async () => {
    worker.use(
      http.get("/events/stats", () =>
        HttpResponse.json({ pending: 0, processing: 0, done: 12, failed: 0, dead: 1 })
      ),
      http.get("/events/deliveries", ({ request }) => {
        expect(new URL(request.url).searchParams.get("status")).toBe("dead");
        return HttpResponse.json([deadDelivery]);
      })
    );

    await renderEventsPage();

    await expect.element(page.getByText("alerting.notify_on_battery_low")).toBeInTheDocument();
    await expect.element(page.getByText("webhook answered 400")).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: /done\s*12/i })).toBeInTheDocument();
  });

  it("queues a dead delivery again when retry is clicked", async () => {
    let retried: string | null = null;
    worker.use(
      http.get("/events/stats", () =>
        HttpResponse.json({ pending: 0, processing: 0, done: 0, failed: 0, dead: 1 })
      ),
      http.get("/events/deliveries", () => HttpResponse.json(retried ? [] : [deadDelivery])),
      http.post("/events/deliveries/:eventSeq/:handler/retry", ({ params }) => {
        retried = `${params.eventSeq}/${params.handler}`;
        return new HttpResponse(null, { status: 204 });
      })
    );

    await renderEventsPage();
    await userEvent.click(page.getByRole("button", { name: "Retry" }));

    await expect.element(page.getByText("No deliveries with this status.")).toBeInTheDocument();
    expect(retried).toBe("7/alerting.notify_on_battery_low");
  });
});
