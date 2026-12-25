import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { NewScenario } from "@/features/automation/NewScenario";
import { CopyScenario } from "@/features/automation/CopyScenario";
import { DeleteScenario } from "@/features/automation/DeleteScenario";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";

let root: Root | null = null;
const created: any[] = [];
const deleted: string[] = [];

const mount = (element: React.ReactNode) => {
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <MemoryRouter initialEntries={["/automation/s1"]}>
        <Routes>
          <Route path="/automation/s1" element={element} />
          <Route path="/automation/new-1" element={<div>Editor of new-1</div>} />
          <Route path="/automation" element={<div>Scenario list</div>} />
        </Routes>
      </MemoryRouter>
    </TestProviders>
  );
};

describe("scenario lifecycle", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    created.length = 0;
    deleted.length = 0;
    worker.use(
      http.get("/api/all", () =>
        HttpResponse.json({
          devices: {
            wall: { id: "wall", config: { name: "Wall" }, product: "core.RWE", capabilities: ["/capability/btn"], capabilityData: [{ id: "btn", type: "PushButtonSensor", device: "wall", config: { name: "Key" } }] },
            plug: { id: "plug", config: { name: "Plug" }, product: "core.RWE", capabilities: ["/capability/sw"], capabilityData: [{ id: "sw", type: "SwitchActuator", device: "plug", config: { name: "Switch" } }] }
          },
          locations: [], capabilities: [], messages: [], interactions: [], status: {}
        })
      ),
      http.post("/interaction", async ({ request }) => {
        const body = (await request.json()) as any;
        created.push(body);
        return HttpResponse.json({ ...body, id: "new-1" });
      }),
      http.delete("/interaction/:id", ({ params }) => {
        deleted.push(String(params.id));
        return HttpResponse.json({});
      })
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("creates a switched-off scenario and opens it", async () => {
    mount(<NewScenario />);
    const create = page.getByRole("button", { name: "Create scenario" });
    await userEvent.click(create);
    expect(created).toHaveLength(0);
    await userEvent.fill(page.getByLabelText("Name"), "Evening");
    await userEvent.click(create);
    await expect.element(page.getByText("Editor of new-1")).toBeInTheDocument();
    expect(created).toHaveLength(1);
    expect(created[0]).toMatchObject({ id: expect.stringMatching(/^[0-9a-f]{32}$/), name: "Evening", tags: { homeScreenVisible: "false" } });
    expect(created[0].validFrom.startsWith("2000-")).toBe(true);
    expect(created[0].rules).toHaveLength(1);
  });

  it("creates the rules of the chosen template", async () => {
    worker.use(
      http.get("/api/all", () =>
        HttpResponse.json({
          devices: {
            plug: { id: "plug", config: { name: "Plug" }, product: "core.RWE", capabilities: ["/capability/sw"], capabilityData: [{ id: "sw", type: "SwitchActuator", device: "plug", config: { name: "Switch" } }] }
          },
          locations: [], messages: [], interactions: [], status: {},
          capabilities: [{ id: "clock", type: "Calendar", config: { name: "Clock" } }, { id: "sun-1", type: "SunriseSunsetSensor", config: { name: "Sun" } }]
        })
      )
    );
    mount(<NewScenario />);
    await userEvent.fill(page.getByLabelText("Name"), "Sunset light");
    await expect.element(page.getByRole("option", { name: /after sunset/ })).toBeInTheDocument();
    await userEvent.selectOptions(page.getByRole("combobox"), "sunsetLight");
    await userEvent.click(page.getByRole("button", { name: "Create scenario" }));
    await expect.element(page.getByText("Editor of new-1")).toBeInTheDocument();
    expect(created[0].rules).toHaveLength(2);
    expect(created[0].rules[0].triggers[0]).toMatchObject({ subtype: "Sunset", properties: { timeToSunset: 30 }, namespace: "SunriseSunsetSensor.RWE", source: "/capability/sun-1" });
    expect(created[0].validFrom.startsWith("2000-")).toBe(true);
  });

  it("copies a scenario switched off and opens the copy", async () => {
    mount(<CopyScenario interaction={{ id: "s1", created: "", modified: "", name: "Evening", validFrom: "2024-01-01T00:00:00Z", validTo: "2099-01-01T00:00:00Z",
      rules: [{ id: "r1", triggers: [], actions: [{ id: "a1", type: "SetState", namespace: "core.RWE", target: "/capability/sw", params: {} }] }] }} />);
    await userEvent.click(page.getByRole("button", { name: "Copy scenario" }));
    await expect.element(page.getByText("Editor of new-1")).toBeInTheDocument();
    expect(created[0]).toMatchObject({ id: expect.stringMatching(/^[0-9a-f]{32}$/), name: "Evening (copy)" });
    expect(created[0].validFrom.startsWith("2000-")).toBe(true);
    expect(created[0].rules[0].id).toMatch(/^[0-9a-f]{32}$/);
  });

  it("deletes nothing before the second confirmation", async () => {
    mount(<DeleteScenario interactionId="s1" />);
    await userEvent.click(page.getByRole("button", { name: "Delete scenario" }));
    await userEvent.click(page.getByRole("button", { name: "Cancel" }));
    expect(deleted).toEqual([]);
    await userEvent.click(page.getByRole("button", { name: "Delete scenario" }));
    await userEvent.click(page.getByRole("button", { name: "Delete permanently" }));
    await expect.element(page.getByText("Scenario list")).toBeInTheDocument();
    expect(deleted).toEqual(["s1"]);
  });
});
