import {describe, expect, it} from "vitest";
import {devicesOfLocation} from "@/features/devices/devicesOfLocation";
import type {Device} from "@/models/Device";

const device = (id: string, type: string) => ({id, type}) as Device;

describe("devicesOfLocation", () => {
    it("skips the id of a device that is gone instead of failing", () => {
        const devices = {a: device("a", "PSS")};

        expect(devicesOfLocation(devices, ["a", "removed"]).map((entry) => entry.id)).toEqual(["a"]);
    });

    it("keeps only the device types the app can show", () => {
        const devices = {a: device("a", "PSS"), b: device("b", "SHCA")};

        expect(devicesOfLocation(devices, ["a", "b"]).map((entry) => entry.id)).toEqual(["a"]);
    });

    it("returns nothing for a room without devices or before the devices have loaded", () => {
        expect(devicesOfLocation({}, undefined)).toEqual([]);
        expect(devicesOfLocation(undefined, ["a"])).toEqual([]);
    });
});
