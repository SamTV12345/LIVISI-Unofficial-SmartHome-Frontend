import {describe, expect, it} from "vitest";
import type {Device} from "@/models/Device";
import {buildHomeSummary, getDevicesForHomeSection, HOME_SECTION_TYPE_GROUPS} from "@/features/home/homeSummary";

const device = (id: string, type: string, state: Record<string, unknown> = {}): Device => ({
    id,
    type,
    manufacturer: "RWE",
    version: "1",
    product: "p",
    serialNumber: id,
    config: {name: id} as Device["config"],
    capabilities: [],
    location: "/location/x",
    tags: {} as Device["tags"],
    capabilityState: [{id: `cap-${id}`, state: Object.fromEntries(Object.entries(state).map(([k, v]) => [k, {value: v}]))}]
});

const byId = (devices: Device[]) => Object.fromEntries(devices.map((d) => [d.id, d]));
const section = (devices: Device[], id: string) => buildHomeSummary(byId(devices)).find((s) => s.id === id)!;

describe("buildHomeSummary", () => {
    it("always lists the five sections in a fixed order", () => {
        expect(buildHomeSummary(undefined).map((s) => s.id)).toEqual(["lighting", "climate", "security", "doorsWindows", "outside"]);
        expect(buildHomeSummary({}).every((s) => s.deviceCount === 0)).toBe(true);
    });

    it("says that nothing is installed for empty sections", () => {
        for (const s of buildHomeSummary({})) expect(s.subtitle).toBe("Noch keine Geräte installiert");
    });

    it("counts the switched-on lights", () => {
        const devices = [device("a", "ISS", {onState: true}), device("b", "PSS", {onState: true}), device("c", "ISS2", {onState: false})];
        expect(section(devices, "lighting")).toMatchObject({deviceCount: 3, subtitle: "2 Gerät(e) eingeschaltet"});
        expect(section([device("c", "ISS2", {onState: false})], "lighting").subtitle).toBe("Alle Geräte aus");
    });

    it("warns about extreme temperatures only", () => {
        expect(section([device("a", "VRCC", {temperature: 29})], "climate").subtitle).toBe("Auffällige Temperatur erkannt");
        expect(section([device("a", "WRT", {temperature: 4.9})], "climate").subtitle).toBe("Auffällige Temperatur erkannt");
        expect(section([device("a", "VRCC", {temperature: 21})], "climate").subtitle).toBe("Alles in Ordnung");
        expect(section([device("a", "VRCC", {})], "climate").subtitle).toBe("Alles in Ordnung");
        expect(section([device("a", "VRCC", {temperature: 28})], "climate").subtitle).toBe("Alles in Ordnung");
    });

    it("reports a smoke alarm", () => {
        expect(section([device("a", "WSD2", {isSmokeAlarm: true})], "security").subtitle).toBe("Alarm erkannt");
        expect(section([device("a", "WSD2", {isSmokeAlarm: false})], "security").subtitle).toBe("Alles in Ordnung");
    });

    it("counts open windows and doors", () => {
        const devices = [device("a", "WDS", {isOpen: true}), device("b", "WDS", {isOpen: true}), device("c", "WDS", {isOpen: false})];
        expect(section(devices, "doorsWindows").subtitle).toBe("2 geöffnet");
        expect(section([device("c", "WDS", {isOpen: false})], "doorsWindows").subtitle).toBe("Alle geschlossen");
    });

    it("counts active outdoor sockets, which are lights as well", () => {
        const devices = [device("a", "PSSO", {onState: true})];
        expect(section(devices, "outside").subtitle).toBe("1 aktiv");
        expect(section(devices, "lighting").deviceCount).toBe(1);
        expect(section([device("a", "PSSO", {onState: false})], "outside").subtitle).toBe("Alles in Ordnung");
    });

    it("ignores devices of other types and devices without state", () => {
        const noState = {...device("a", "ISS"), capabilityState: undefined};
        expect(section([noState, device("z", "ROLL")], "lighting")).toMatchObject({deviceCount: 1, subtitle: "Alle Geräte aus"});
    });

    it("only trusts boolean values for flags", () => {
        expect(section([device("a", "ISS", {onState: "true"})], "lighting").subtitle).toBe("Alle Geräte aus");
    });
});

describe("getDevicesForHomeSection", () => {
    const devices = byId([device("a", "ISS"), device("b", "VRCC"), device("c", "PSSO"), device("d", "WDS"), device("e", "WSD2"), device("f", "XYZ")]);

    it("returns the devices of every section", () => {
        expect(getDevicesForHomeSection("lighting", devices).map((d) => d.id)).toEqual(["a", "c"]);
        expect(getDevicesForHomeSection("climate", devices).map((d) => d.id)).toEqual(["b"]);
        expect(getDevicesForHomeSection("security", devices).map((d) => d.id)).toEqual(["e"]);
        expect(getDevicesForHomeSection("doorsWindows", devices).map((d) => d.id)).toEqual(["d"]);
        expect(getDevicesForHomeSection("outside", devices).map((d) => d.id)).toEqual(["c"]);
    });

    it("is empty without devices", () => {
        expect(getDevicesForHomeSection("lighting", undefined)).toEqual([]);
    });

    it("agrees with the summary's counts", () => {
        for (const s of buildHomeSummary(devices)) {
            expect(getDevicesForHomeSection(s.id, devices)).toHaveLength(s.deviceCount);
        }
        expect(Object.keys(HOME_SECTION_TYPE_GROUPS)).toHaveLength(5);
    });
});

describe("lighting with Hue lights and dimmers", () => {
    it("counts every kind of Hue light as lighting", () => {
        const types = ["OnOffLight", "DimmableLight", "ColorTemperatureLight", "ColorLight", "ExtendedColorLight", "Luminaire"];
        const devices = types.map((type, index) => device(`h${index}`, type));
        expect(section(devices, "lighting").deviceCount).toBe(6);
        expect(getDevicesForHomeSection("lighting", byId(devices))).toHaveLength(6);
    });

    it("tells which Hue lights are on by onOff or by brightness", () => {
        const devices = [
            device("a", "OnOffLight", {onOff: true}),
            device("b", "DimmableLight", {brightness: 40}),
            device("c", "ExtendedColorLight", {brightness: 0}),
            device("d", "OnOffLight", {onOff: false, brightness: 80})
        ];
        expect(section(devices, "lighting").subtitle).toBe("2 Gerät(e) eingeschaltet");
        expect(section([devices[2]], "lighting").subtitle).toBe("Alle Geräte aus");
    });

    it("counts a dimmer as lighting, on when its level is above zero", () => {
        expect(section([device("a", "ISD2", {dimLevel: 30})], "lighting")).toMatchObject({deviceCount: 1, subtitle: "1 Gerät(e) eingeschaltet"});
        expect(section([device("a", "ISD2", {dimLevel: 0})], "lighting").subtitle).toBe("Alle Geräte aus");
    });

    it("does not count a Hue light as outside or climate", () => {
        const devices = [device("a", "OnOffLight", {onOff: true})];
        expect(section(devices, "outside").deviceCount).toBe(0);
        expect(section(devices, "climate").deviceCount).toBe(0);
    });
});
