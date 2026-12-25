import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { EditDevice } from "@/features/devices/EditDevice";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";
import { queryClient } from "@/app/queryClient";
import { useAllThings } from "@/app/allThings";

let root: Root | null = null;

const Loaded = () => <EditDevice device={useAllThings().devices.d1} />;

describe("EditDevice", () => {
  let plug: object = {};
  const saved: Array<{ id: string; body: any }> = [];

  const show = () => {
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    root.render(
      <TestProviders>
        <MemoryRouter>
          <Loaded />
        </MemoryRouter>
      </TestProviders>
    );
  };

  beforeEach(async () => {
    plug = {};
    await i18next.changeLanguage("en");
    queryClient.clear();
    saved.length = 0;
    worker.use(
      http.get("/api/all", () =>
        HttpResponse.json({
          devices: { d1: { id: "d1", serialNumber: "S1", location: "/location/a", config: { name: "Lamp" }, ...plug } },
          locations: [
            { id: "a", config: { name: "Kitchen" }, devices: ["d1"] },
            { id: "b", config: { name: "Hall" }, devices: [] }
          ],
          capabilities: {}, messages: [], interactions: [], status: {}
        })
      ),
      http.put("/device/:id", async ({ params, request }) => {
        const body = (await request.json()) as { tags?: object };
        saved.push({ id: String(params.id), body });
        plug = { ...plug, tags: body.tags };
        return HttpResponse.json({});
      })
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("saves the new name and room and keeps the other fields", async () => {
    show();
    const name = page.getByLabelText("Name");
    await expect.element(name).toHaveValue("Lamp");
    await userEvent.fill(name, "Reading lamp");
    await userEvent.selectOptions(page.getByRole("combobox"), "b");
    await userEvent.click(page.getByRole("button", { name: "Save" }));
    await expect.element(page.getByText("Saved.")).toBeInTheDocument();
    expect(saved).toHaveLength(1);
    expect(saved[0].body).toMatchObject({ serialNumber: "S1", location: "/location/b", config: { name: "Reading lamp" } });
  });

  it("sends nothing for an empty name", async () => {
    show();
    await userEvent.fill(page.getByLabelText("Name"), "  ");
    await userEvent.click(page.getByRole("button", { name: "Save" }));
    await expect.element(page.getByLabelText("Name")).toBeInvalid();
    expect(saved).toEqual([]);
  });

  it("keeps what was typed when the controller refuses, and says why it did", async () => {
    show();
    worker.use(http.put("/device/:id", () =>
      HttpResponse.json({ error: "x", errorcode: 3001, description: "Invalid", messages: ["volatile: object expected"] }, { status: 502 })
    ));
    await userEvent.fill(page.getByLabelText("Name"), "Reading lamp");
    await userEvent.selectOptions(page.getByRole("combobox"), "b");
    await userEvent.click(page.getByRole("button", { name: "Save" }));
    await expect.element(page.getByText("The device could not be saved.", { exact: true })).toBeInTheDocument();
    await expect.element(page.getByText(/^The controller does not accept these values\. \(code 3001\)\s+volatile: object expected$/)).toBeInTheDocument();
    await expect.element(page.getByLabelText("Name")).toHaveValue("Reading lamp");
    await expect.element(page.getByRole("combobox")).toHaveValue("b");
  });

  it("changes what a plug is used for, with its picture", async () => {
    plug = { type: "PSS", product: "CosipDevices.RWE", version: "1.0", tags: { type: "TOtherId", typeCategory: "TCOtherId", internal: "x" } };
    show();
    const use = page.getByRole("combobox", { name: "Category and icon" });
    await expect.element(use).toHaveValue("TCOtherId/TOtherId");
    await userEvent.selectOptions(use, "Hi-fi system");
    expect(document.querySelector(".lucide-boom-box")).not.toBeNull();
    await userEvent.click(page.getByRole("button", { name: "Save" }));
    await expect.element(page.getByText("Saved.")).toBeInTheDocument();
    expect(saved[0].body).toMatchObject({ config: { name: "Lamp" }, tags: { type: "THomeEntertainmentSystemId", typeCategory: "TCEntertainmentId", internal: "x" } });
    await expect.element(use).toHaveValue("TCEntertainmentId/THomeEntertainmentSystemId");
  });

  it("says that a plug has no use yet and does not invent one", async () => {
    plug = { type: "PSS", product: "CosipDevices.RWE", version: "1.0" };
    show();
    await expect.element(page.getByRole("combobox", { name: "Category and icon" })).toMatchTextContent("Not set");
    await userEvent.click(page.getByRole("button", { name: "Save" }));
    await expect.poll(() => saved.length).toBe(1);
    expect(saved[0].body.tags).toBeUndefined();
  });
});
