import { describe, expect, it } from "vitest";
import { hueCapabilityId, hueParts, readHueLightState } from "@/features/devices/controls/hueLightState";
import type { Device } from "@/models/Device";

const withStates = (capabilityState: unknown): Device => ({ capabilityState }) as unknown as Device;

describe("readHueLightState", () => {
  it("reads the states of a colour light", () => {
    const state = readHueLightState(
      withStates([
        { id: "a", state: { brightness: { value: 80 } } },
        { id: "b", state: { colorTemperature: { value: 300 } } },
        { id: "c", state: { hue: { value: 12 } } },
        { id: "d", state: { saturation: { value: 200 } } }
      ])
    );
    expect(state).toEqual({ on: true, brightness: 80, colorTemperature: 300, hue: 12, saturation: 200 });
  });

  it("takes on/off from the onOff state of an OnOffLight, not from a brightness", () => {
    expect(readHueLightState(withStates([{ id: "a", state: { onOff: { value: false } } }])).on).toBe(false);
    expect(readHueLightState(withStates([{ id: "a", state: { onOff: { value: true } } }])).on).toBe(true);
    expect(readHueLightState(withStates([{ id: "a", state: { onOff: { value: "x" } } }])).on).toBeUndefined();
  });

  it("treats a dimmed light as off when its brightness is 0", () => {
    expect(readHueLightState(withStates([{ id: "a", state: { brightness: { value: 0 } } }])).on).toBe(false);
  });

  it("finds the capability that holds a state, so a command can address it", () => {
    const device = withStates([
      { id: "a", state: { brightness: { value: 80 } } },
      { id: "b", state: { onOff: { value: true } } }
    ]);
    expect(hueCapabilityId(device, "brightness")).toBe("a");
    expect(hueCapabilityId(device, "onOff", "boolean")).toBe("b");
    expect(hueCapabilityId(device, "colorTemperature")).toBeUndefined();
  });

  it("copes with a light without any state yet", () => {
    expect(readHueLightState(withStates(undefined))).toEqual({
      on: undefined,
      brightness: undefined,
      colorTemperature: undefined,
      hue: undefined,
      saturation: undefined
    });
  });

  describe("a Luminaire with an upper and a lower light", () => {
    const luminaire = {
      capabilityData: [
        { id: "top", type: "BrightnessTop" },
        { id: "bottom", type: "BrightnessBottom" }
      ],
      capabilityState: [
        { id: "top", state: { brightness: { value: 70 } } },
        { id: "bottom", state: { brightness: { value: 0 } } }
      ]
    } as unknown as Device;

    it("tells the parts apart by the type of their capabilities", () => {
      expect(hueParts(luminaire)).toEqual(["Top", "Bottom"]);
    });

    it("reads and addresses each part on its own", () => {
      expect(readHueLightState(luminaire, "Top").brightness).toBe(70);
      expect(readHueLightState(luminaire, "Bottom").on).toBe(false);
      expect(hueCapabilityId(luminaire, "brightness", "number", "Bottom")).toBe("bottom");
      expect(hueCapabilityId(luminaire, "brightness")).toBeUndefined();
    });

    it("treats a light without part types as one part", () => {
      expect(hueParts(withStates([{ id: "a", state: { brightness: { value: 1 } } }]))).toEqual([""]);
      expect(hueParts(withStates([]))).toEqual([""]);
    });
  });
});
