import { describe, expect, it } from "vitest";
import { readHueLightState } from "@/features/devices/cards/hueLightState";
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
    expect(state).toEqual({ on: undefined, brightness: 80, colorTemperature: 300, hue: 12, saturation: 200 });
  });

  it("only reports on/off when the controller sends a boolean onState", () => {
    expect(readHueLightState(withStates([{ id: "a", state: { onState: { value: true } } }])).on).toBe(true);
    expect(readHueLightState(withStates([{ id: "a", state: { onState: { value: "x" } } }])).on).toBeUndefined();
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
