import {describe, expect, it} from "vitest";
import {buildDeviceUpdate, isDeviceEditValid, locationIdOf, readUse, useValueOf} from "@/features/devices/editDevice";

describe("editDevice", () => {
    it("keeps every other field of the device and changes name and room", () => {
        const device = {id: "d1", serialNumber: "S1", location: "/location/old", config: {name: "Alt", protocolId: "Cosip"}};
        expect(buildDeviceUpdate(device, "  Neu ", "new")).toEqual({
            id: "d1", serialNumber: "S1", location: "/location/new", config: {name: "Neu", protocolId: "Cosip"}
        });
    });

    it("leaves the room untouched when none is chosen", () => {
        expect(buildDeviceUpdate({location: "/location/old", config: {}}, "A", "").location).toBe("/location/old");
    });

    it("reads the room id from the link, with or without a leading slash", () => {
        expect(locationIdOf({location: "/location/abc"})).toBe("abc");
        expect(locationIdOf({location: "location/abc"})).toBe("abc");
        expect(locationIdOf({})).toBe("");
    });

    it("changes the use and keeps the other tags, and leaves them alone without a choice", () => {
        const device = {config: {}, tags: {type: "TOtherId", typeCategory: "TCOtherId", internal: "x"}};
        expect(buildDeviceUpdate(device, "A", "", readUse("TCEntertainmentId/TRadioId")).tags)
            .toEqual({type: "TRadioId", typeCategory: "TCEntertainmentId", internal: "x"});
        expect(buildDeviceUpdate(device, "A", "", readUse("")).tags).toBe(device.tags);
        expect(useValueOf(device.tags)).toBe("TCOtherId/TOtherId");
        expect(useValueOf(undefined)).toBe("");
    });

    it("rejects an empty name", () => {
        expect(isDeviceEditValid("   ")).toBe(false);
        expect(isDeviceEditValid("Lampe")).toBe(true);
    });
});
