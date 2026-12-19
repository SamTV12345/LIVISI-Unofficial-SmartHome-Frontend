import {describe, expect, it} from "vitest";
import {deviceKind, groupByRoom, isQrSquare, qrPath, selectedCount, startsWithSetup, type MatterDevice} from "@/features/settings/matter/matterModel";

const device = (name: string, room: string | null, extra: Partial<MatterDevice> = {}): MatterDevice => ({
    id: name,
    name,
    room,
    abilities: ["switch"],
    reachable: true,
    selected: false,
    ...extra
});

describe("matterModel", () => {
    it("groups by room, rooms alphabetically, devices without a room last", () => {
        const groups = groupByRoom([
            device("Stereo", "Wohnzimmer"),
            device("Lampe", null),
            device("Fenster", "Küche"),
            device("Radio", "Wohnzimmer"),
            device("Flur", "  ")
        ]);
        expect(groups.map((group) => group.room)).toEqual(["Küche", "Wohnzimmer", null]);
        expect(groups[1].devices.map((entry) => entry.name)).toEqual(["Radio", "Stereo"]);
        expect(groups[2].devices.map((entry) => entry.name)).toEqual(["Flur", "Lampe"]);
    });

    it("has no groups for no devices", () => {
        expect(groupByRoom([])).toEqual([]);
    });

    it("tells lights, contacts, heating and switches apart", () => {
        expect(deviceKind(device("a", null, {abilities: ["light"]}))).toBe("light");
        expect(deviceKind(device("b", null, {abilities: ["contact"]}))).toBe("contact");
        expect(deviceKind(device("c", null, {abilities: ["switch"]}))).toBe("switch");
        expect(deviceKind(device("e", null, {abilities: ["thermostat"]}))).toBe("thermostat");
        expect(deviceKind(device("d", null, {abilities: ["switch", "light"]}))).toBe("light");
    });

    it("counts what is offered and opens the set-up only while nothing is", () => {
        const none = [device("a", null), device("b", null)];
        expect(selectedCount(none)).toBe(0);
        expect(startsWithSetup(none)).toBe(true);
        const some = [device("a", null, {selected: true}), device("b", null)];
        expect(selectedCount(some)).toBe(1);
        expect(startsWithSetup(some)).toBe(false);
    });

    it("draws only the dark modules, moved inside the quiet zone", () => {
        // 2 x 2 modules: dark at (0,0) and (1,1).
        expect(qrPath(2, "1001")).toBe("M4,4h1v1h-1zM5,5h1v1h-1z");
        expect(qrPath(2, "0000")).toBe("");
    });

    it("accepts only a square of ones and zeros", () => {
        expect(isQrSquare(2, "1001")).toBe(true);
        expect(isQrSquare(2, "100")).toBe(false);
        expect(isQrSquare(2, "10x1")).toBe(false);
        expect(isQrSquare(0, "")).toBe(false);
    });
});
