import { page, userEvent } from "vitest/browser";
import { http, HttpResponse } from "msw";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { MemoryRouter } from "react-router-dom";
import { createRoot, Root } from "react-dom/client";
import { act, Suspense } from "react";
import { publishSocketMessage } from "@/app/realtime/socketMessages";
import { queryClient } from "@/app/queryClient";
import { DeviceIcon } from "@/features/devices/DeviceIcon";
import { PluginFormPage } from "@/features/devices/pluginPages/PluginFormPage";
import type { DevicePatch, PluginForm } from "@/features/devices/pluginPages/pluginForm";
import catalog from "@/features/devices/wizard/catalog.json";
import { type InclusionData, pageIn } from "@/features/devices/wizard/inclusion";
import inclusion from "@/features/devices/wizard/inclusion.json";
import { i18next } from "@/language/i18n";
import type { Device } from "@/models/Device";
import { worker } from "@/test/msw/browser";
import { TestProviders } from "@/test/renderWithProviders";

type Action = { type: string; target: string; namespace: string; params: Record<string, { type: string; value: unknown }> };

const data = inclusion as unknown as InclusionData;

const formOf = (uid: string, custom: string, nth = 0): PluginForm => {
  const entry = data.devices[uid];
  const found = [...entry.before, ...entry.after].filter((entryPage) => "custom" in entryPage && entryPage.custom === custom)[nth];
  if (!found || "framework" in found) throw new Error(`${uid} has no ${custom}`);
  return pageIn(found, "en") as PluginForm;
};
const catalogFormOf = (id: string, custom: string): PluginForm =>
  (catalog as unknown as { id: string; en: { pages: PluginForm[] } }[]).find((entry) => entry.id === id)!.en.pages.find((entryPage) => entryPage.custom === custom)!;

const capability = (id: string, type: string, config: object = {}) => ({ id, type, device: "/device/new", config: { name: type, activityLogActive: true, ...config } });

let root: Root | null = null;

describe("plugin pages", () => {
  let capabilities: ReturnType<typeof capability>[] = [];
  let otherDevices: Record<string, unknown> = {};
  let answer: (action: Action) => object = () => ({});
  const actions: Action[] = [];
  const configured: Record<string, unknown>[] = [];
  const interactions: { rules: unknown[] }[] = [];
  const went: (number | "finish")[] = [];
  const patches: DevicePatch[] = [];

  beforeEach(async () => {
    await i18next.changeLanguage("en");
    queryClient.clear();
    for (const list of [actions, configured, interactions, went, patches]) list.length = 0;
    otherDevices = {};
    answer = () => ({});
    worker.use(
      http.get("/api/all", () =>
        HttpResponse.json({
          devices: { new: { id: "new", type: "X", config: { name: "New" }, capabilities: capabilities.map(({ id }) => "/capability/" + id) }, ...otherDevices },
          capabilities: [...capabilities, { id: "wall-t", type: "TemperatureSensor", device: "/device/wall", config: { name: "T" } }],
          locations: [], messages: [], interactions: [], status: {}
        })
      ),
      http.get("/capability/:id", ({ params }) => HttpResponse.json(capabilities.find(({ id }) => id === params.id))),
      http.put("/capability/:id/config", async ({ request, params }) => {
        configured.push({ id: params.id, ...((await request.json()) as object) });
        return new HttpResponse(null, { status: 204 });
      }),
      http.post("/interaction", async ({ request }) => {
        interactions.push((await request.json()) as { rules: unknown[] });
        return HttpResponse.json({});
      }),
      http.post("/action", async ({ request }) => {
        const action = (await request.json()) as Action;
        actions.push(action);
        return HttpResponse.json({ resultCode: "Success", properties: {}, ...answer(action) });
      })
    );
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  const show = (form: PluginForm, refused = false) => {
    const container = document.createElement("div");
    document.body.appendChild(container);
    const own = createRoot(container);
    root = own;
    // An answer may still come when the test is over; it must not count for the next one.
    const go = (where: number | "finish") => {
      if (root === own) went.push(where);
    };
    own.render(
      <TestProviders>
        <MemoryRouter>
          <Suspense>
            <PluginFormPage
              form={form}
              deviceId="new"
              refused={refused}
              onChange={(patch) => patches.push(patch)}
              onNext={(pages = 1) => go(pages)}
              onFinish={() => go("finish")}
            />
          </Suspense>
        </MemoryRouter>
      </TestProviders>
    );
  };
  const click = (name: string | RegExp) => userEvent.click(page.getByRole("button", { name }));
  const valuesOf = (action: Action) => Object.fromEntries(Object.entries(action.params).map(([name, { value }]) => [name, value]));
  const calibration = (calibrationStep: string, value?: string) =>
    act(() => publishSocketMessage({ type: "RollerShutterCalibrated", namespace: "", source: "/capability/s", timestamp: "", properties: { calibrationStep, value } }));

  it("takes the PIN of a Bluetooth device and says when it was wrong", async () => {
    show(formOf("BLEDevices.Medion.BT-PSS.1.0", "devicePin"), true);
    await expect.element(page.getByRole("alert")).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: "Next" })).toBeDisabled();
    await userEvent.fill(page.getByRole("textbox"), "ab1234");
    await click("Next");
    expect(patches).toEqual([{ volatile: { pin: "AB1234" } }]);
    expect(went).toEqual([1]);
  });

  it("takes the key of an energy meter", async () => {
    show(formOf("PowerControl.RWE.SmartMeter.2.0", "encryptionKey"));
    await userEvent.fill(page.getByRole("textbox"), "0123456789abcdef");
    await click("Next");
    expect(patches).toEqual([{ volatile: { MBusEncryptionKey: "0123456789abcdef" }, tags: { units: "kWh", usage: "Monthly" } }]);
  });

  it("stores a day and night tariff, starting with the one that is there", async () => {
    capabilities = [capability("e", "EnergyConsumptionSensor")];
    answer = ({ type }) => (type === "GetTariffs" ? { properties: { tariff: JSON.stringify([{ StartDate: "2020-01-01T00:00:00Z", BasePrice: 9.5, Tariff: 0.3 }]) } } : {});
    show(formOf("PowerControl.RWE.SmartMeter.2.0", "tariff"));
    await click(/day/i);
    const fields = page.getByRole("textbox");
    await expect.element(fields.nth(1)).toHaveValue("9.5");
    await userEvent.fill(fields.nth(2), "0,35");
    await userEvent.fill(fields.nth(3), "0,25");
    await userEvent.fill(fields.nth(4), "80");
    await click("Next");
    await expect.poll(() => went).toEqual([1]);
    expect(actions[1]).toMatchObject({ type: "SetTariff", target: "/product/PowerControl.RWE/2.0", namespace: "PowerControl.RWE" });
    expect(valuesOf(actions[1])).toMatchObject({ CapabilityId: "e", BasePrice: 9.5, Tariff: 0.35, LowTariff: 0.25, MonthlyPrepaymentAmount: 80 });
  });

  it("lets the user go on when the controller refuses a tariff", async () => {
    capabilities = [capability("e", "EnergyConsumptionSensor")];
    answer = ({ type }) => (type === "SetTariff" ? { resultCode: "UnexpectedFailure" } : {});
    show(formOf("BLEDevices.Medion.BT-PSS.1.0", "tariff"));
    await userEvent.fill(page.getByRole("textbox"), "0.3");
    await click("Next");
    await click("Continue without this setting");
    expect(went).toEqual([1]);
  });

  it("stores no compensation when the question is answered with no", async () => {
    capabilities = [capability("g", "GenerationMeterEnergySensor")];
    show(formOf("PowerControlSolar.RWE.GenerationMeter.2.10", "tariff"));
    await click(/^no$/i);
    await expect.poll(() => went).toEqual([1]);
    expect(actions[1].type).toBe("SetGenerationTariff");
    expect(valuesOf(actions[1])).toMatchObject({ CapabilityId: "g", Tariff: 0, IsDefaultTariff: true });
  });

  it("tests the siren only when asked to", async () => {
    capabilities = [capability("a", "SirenActuator")];
    show(formOf("CosipDevices.RWE.SIR.1.0", "sirenTest"));
    await expect.element(page.getByRole("button", { name: "Next" })).toBeInTheDocument();
    expect(actions).toEqual([]);
    await click(/play/i);
    await expect.poll(() => actions.length).toBe(1);
    expect(actions[0]).toMatchObject({ type: "ActivateSiren", target: "/capability/a" });
    expect(valuesOf(actions[0])).toEqual({ channel: "Alarm", offTimer: 3000 });
  });

  it("calibrates a shutter with the ways its actuator measures", async () => {
    capabilities = [capability("s", "RollerShutterActuator")];
    show(formOf("CosipDevices.RWE.ISR2.1.0", "shutterCalibration"));
    await click(/start calibration/i);
    await expect.poll(() => actions.length).toBe(1);
    await calibration("Initialized");
    await click("Next");
    await expect.element(page.getByRole("button", { name: "Next" })).toBeDisabled();
    await calibration("MeasuredFullDown", "200");
    await click("Next");
    await calibration("MeasuredFullUp", "220");
    await click("Next");
    await click("Next");
    await expect.poll(() => configured).toEqual([{ id: "s", timeFullUp: 220, timeFullDown: 200 }]);
    await act(() => publishSocketMessage({ type: "ConfigurationChanged", namespace: "", source: "", timestamp: "", data: { capabilities: [{ id: "s" }] } }));
    await expect.poll(() => went).toEqual([1]);
    expect(actions.map(({ type }) => type)).toEqual(["StartCalibration", "StopCalibration"]);
  });

  it("starts the calibration again when a way was too short", async () => {
    capabilities = [capability("s", "RollerShutterActuator")];
    show(formOf("CosipDevices.RWE.ISR2.1.0", "shutterCalibration"));
    await click(/start calibration/i);
    await expect.poll(() => actions.length).toBe(1);
    await calibration("Initialized");
    await click("Next");
    await calibration("MeasuredFullDown", "20");
    await click("Next");
    await calibration("MeasuredFullUp", "220");
    await click("Next");
    await expect.element(page.getByRole("button", { name: /repeat calibration/i })).toBeInTheDocument();
    expect(configured).toEqual([]);
  });

  it("stores the valve type and lets a circuit follow a room climate", async () => {
    capabilities = [capability("v1", "ValveActuator", { valveIndex: 1 }), capability("v2", "ValveActuator", { valveIndex: 2 })];
    otherDevices = {
      wall: { id: "wall", type: "WRT", product: "CosipDevices.RWE", config: { name: "Wall" }, capabilities: ["/capability/wall-t"] },
      climate: { id: "climate", type: "VRCC", config: { name: "Bathroom climate", underlyingDeviceIds: "wall" }, capabilities: [] }
    };
    show(formOf("CosipDevices.RWE.FSC8.1.0", "heatingCircuits"));
    await click(/normally open/i);
    await expect.poll(() => configured).toEqual([{ id: "v1", valveType: "NormalOpen" }, { id: "v2", valveType: "NormalOpen" }]);
    await click(/Bathroom climate/);
    await userEvent.click(page.getByRole("checkbox").nth(1));
    await click("OK");
    await expect.element(page.getByText("Heating circuit 2")).toBeInTheDocument();
    await click("Finished");
    await expect.poll(() => went).toEqual([1]);
    expect(interactions[0].rules).toMatchObject([
      { triggers: [{ type: "Event", source: "/capability/wall-t" }], actions: [{ type: "ControlValve", target: "/capability/v2" }] }
    ]);
  });

  it("stores the address of the computer to wake", async () => {
    capabilities = [capability("w", "WOLActuator")];
    show(formOf("WOLActuator.RWE.WakeOnLan.2.0", "macAddress"));
    await userEvent.fill(page.getByRole("textbox"), "001a2b3c4d5e");
    await click("Next");
    await expect.poll(() => configured).toEqual([{ id: "w", MACAddress: "00:1A:2B:3C:4D:5E" }]);
  });

  it("checks the key code of the door lock and waits for the lock", async () => {
    answer = ({ params }) => (params.pairingCode?.value === "WRONG1" ? { properties: { error: "InvalidPairingCode" } } : {});
    show(formOf("ENTR.Yale.ENTR.2.0", "lockCode"));
    const field = page.getByPlaceholder(/code/i);
    await userEvent.fill(field, "WRONG1");
    await click("Next");
    await expect.element(page.getByRole("alert")).toBeInTheDocument();
    expect(went).toEqual([]);
    await userEvent.fill(field, "RIGHT1");
    await click("Next");
    await expect.poll(() => actions.length).toBe(2);
    await act(() => publishSocketMessage({ type: "ConfigurationChanged", namespace: "", source: "", timestamp: "", data: { devices: [{ id: "new" }] } }));
    await expect.poll(() => went).toEqual([1]);
  });

  it("asks twice before the door lock goes without a PIN", async () => {
    capabilities = [capability("d", "DoorLock")];
    const { texts } = formOf("ENTR.Yale.ENTR.2.0", "lockPin");
    show(formOf("ENTR.Yale.ENTR.2.0", "lockPin"));
    await click(texts.InclusionSkipSetupPinButtonTag);
    expect(configured).toEqual([]);
    await click(texts.InclusionSetupPINModalOKButtonTag);
    await expect.poll(() => went).toEqual(["finish"]);
    expect(configured).toEqual([{ id: "d", hasPin: false }]);
  });

  it("tells which of address and password of the camera is wrong, and keeps what was right", async () => {
    answer = ({ params }) =>
      params.password.value === "right" ? { properties: { model: "SNH", serial: "123" } } : { resultCode: "UnexpectedFailure", properties: { errorCode: "Unauthorized" } };
    const form = formOf("Camera.Samsung.SmartCam.2.0", "camera");
    show(form);
    await userEvent.fill(page.getByPlaceholder("192.168.0.10"), "10.0.0.9");
    await userEvent.fill(page.getByPlaceholder(form.texts.PasswordPlaceholder), "wrong");
    await click("Next");
    await expect.element(page.getByRole("alert")).toHaveTextContent(form.texts.PasswordInvalidErrorMessage);
    await userEvent.fill(page.getByPlaceholder(form.texts.PasswordPlaceholder), "right");
    await click("Next");
    await expect.element(page.getByText("SNH")).toBeInTheDocument();
    expect(patches).toEqual([{ config: { IP: "10.0.0.9" }, volatile: { password: "right" } }]);
  });

  it("starts with the gateway address the controller knows", async () => {
    answer = ({ type }) => (type === "GetGatewayIp" ? { properties: { gatewayIp: "10.0.0.7" } } : {});
    show(catalogFormOf("Appliances.Miele.DescTag", "gatewayIp"));
    await expect.element(page.getByRole("textbox")).toHaveValue("10.0.0.7");
    await click("Next");
    await expect.poll(() => went).toEqual([1]);
    expect(valuesOf(actions.at(-1)!)).toEqual({ gatewayIp: "10.0.0.7" });
  });

  it("pairs the heating with address and login", async () => {
    answer = ({ type, params }) =>
      type === "GetPairingStatus" ? {} : { properties: params.pin ? { isPairingCompleted: "True" } : { ipAddress: "10.0.0.8", userName: "home" } };
    show(catalogFormOf("EasyHomeControl.Buderus.EasyHomeControl.2.0", "heatingPairing"));
    await userEvent.fill(page.getByRole("textbox"), "10.0.0.8");
    await click("Next");
    await expect.element(page.getByRole("textbox").first()).toHaveValue("home");
    await userEvent.fill(page.getByLabelText(/XXXX/), "abcd");
    await click("Next");
    await expect.poll(() => went).toEqual([1]);
    expect(valuesOf(actions.at(-1)!)).toEqual({ ipAddress: "10.0.0.8", userName: "home", pin: "abcd" });
  });

  it("skips the feed-in limit when there is one already, and stores a new one on the inverter", async () => {
    show(formOf("EnergyDevices.SMA.Inverter.2.0", "feedInLimitQuestion"));
    await click(/^yes$/i);
    expect(went).toEqual([2]);
    root?.unmount();
    document.body.innerHTML = "";
    capabilities = [capability("l", "GenerationControl")];
    otherDevices = { inv: { id: "inv", type: "Inverter", product: "EnergyDevices.SMA", config: { name: "I" }, capabilities: ["/capability/l"] } };
    queryClient.clear();
    show(formOf("EnergyDevices.SMA.Inverter.2.0", "feedInLimit"));
    await userEvent.fill(page.getByRole("textbox"), "70");
    await click("Next");
    await expect.poll(() => actions.length).toBe(1);
    expect(actions[0]).toMatchObject({ type: "SetGenerationLimit", target: "/capability/l" });
    expect(valuesOf(actions[0])).toEqual({ limitPercent: 70 });
  });

  it("shows a plug with the picture of what it is used for", async () => {
    const container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    const plug = (type?: string, typeCategory?: string) => ({ id: "p", type: "PSS", config: { name: "P" }, tags: { type, typeCategory } }) as unknown as Device;
    await act(() => root?.render(<>
      <DeviceIcon device={plug("THomeEntertainmentSystemId", "TCEntertainmentId")} />
      <DeviceIcon device={plug("TOtherId", "TCOtherId")} />
      <DeviceIcon device={plug()} />
    </>));
    const pictures = [...document.querySelectorAll("svg")].map((svg) => svg.classList.value.match(/lucide-(?!icon)[\w-]+/)?.[0]);
    expect(pictures).toEqual(["lucide-boom-box", "lucide-plug", "lucide-plug"]);
  });
});
