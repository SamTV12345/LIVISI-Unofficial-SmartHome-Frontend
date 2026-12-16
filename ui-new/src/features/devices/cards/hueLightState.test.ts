import { describe, expect, it } from "vitest";
import { hueCapabilityId, readHueLightState } from "@/features/devices/cards/hueLightState";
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
});
