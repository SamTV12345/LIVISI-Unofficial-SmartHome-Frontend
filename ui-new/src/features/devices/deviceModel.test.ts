import {describe, expect, it} from "vitest";
import {climateOf, devicesWithProblem, groupByRoom, isOn, lastChangeOf, matchesSearch, problemOf, sirenCommand, switchCommand} from "@/features/devices/deviceModel";
import {aDevice} from "@/test/devices";

describe("problems of a device", () => {
    const smoke = aDevice("smoke", "WSD2", {states: {isSmokeAlarm: true}, state: {isReachable: false}});
    const gone = aDevice("gone", "RST", {state: {isReachable: false, isBatteryLow: true}});
    const weak = aDevice("weak", "WDS", {state: {isReachable: true, isBatteryLow: true}});
    const well = aDevice("well", "PSS", {state: {isReachable: true, isBatteryLow: false}});

    it("names the most urgent one", () => {
        expect([smoke, gone, weak, well].map(problemOf)).toEqual(["smoke", "unreachable", "batteryLow", undefined]);
    });

    it("lists the devices by urgency and leaves out the healthy ones", () => {
        expect(devicesWithProblem([well, weak, gone, smoke]).map((device) => device.id)).toEqual(["smoke", "gone", "weak"]);
    });
});

describe("climate", () => {
    it("heats while the room is colder than wished for", () => {
        const room = (temperature: number, setpointTemperature: number) => aDevice("c", "VRCC", {states: {temperature, setpointTemperature}});
        expect(climateOf(room(20.8, 21.5)).heating).toBe(true);
        expect(climateOf(room(21.5, 21.5)).heating).toBe(false);
        expect(climateOf(room(22, 21.5)).heating).toBe(false);
    });

    it("does not heat when a value is missing", () => {
        expect(climateOf(aDevice("c", "VRCC", {states: {setpointTemperature: 21}}))).toEqual({temperature: undefined, setpoint: 21, humidity: undefined, heating: false});
    });
});

describe("switching", () => {
    it("knows where each kind of device is switched", () => {
        const plug = switchCommand(aDevice("p", "PSS", {states: {onState: false}}));
        expect(plug).toMatchObject({capabilityId: "p-onState", property: "onState", namespace: "CosipDevices.RWE", on: false});
        expect(plug?.valueFor(true)).toBe(true);

        const dimmer = switchCommand(aDevice("d", "ISD2", {states: {dimLevel: 40}}));
        expect(dimmer).toMatchObject({property: "dimLevel", on: true});
        expect([dimmer?.valueFor(true), dimmer?.valueFor(false)]).toEqual([100, 0]);

        const lamp = switchCommand(aDevice("l", "DimmableLight", {states: {brightness: 0}}));
        expect(lamp).toMatchObject({property: "brightness", namespace: "core.RWE", on: false});
    });

    it("has no command for a sensor, and none for a plug that reports nothing", () => {
        expect(switchCommand(aDevice("w", "WDS", {states: {isOpen: true}}))).toBeUndefined();
        expect(switchCommand(aDevice("p", "PSS"))).toBeUndefined();
    });

    it("never takes a siren for a light", () => {
        const detector = aDevice("s", "WSD2", {states: {onState: true, isSmokeAlarm: false}});
        expect(switchCommand(detector)).toBeUndefined();
        expect(isOn(detector)).toBeUndefined();
        expect(sirenCommand(detector)).toMatchObject({capabilityId: "s-onState", on: true});
        expect(sirenCommand(aDevice("p", "PSS", {states: {onState: true}}))).toBeUndefined();
    });
});

describe("lists", () => {
    it("puts rooms and devices in the order of their names, without a room last", () => {
        const groups = groupByRoom([
            aDevice("1", "PSS", {name: "Radio"}),
            aDevice("2", "PSS", {name: "PC", room: "Büro"}),
            aDevice("3", "PSS", {name: "Lampe", room: "Büro"}),
            aDevice("4", "PSS", {name: "Ventilator", room: "Bad"})
        ]);
        expect(groups.map((group) => [group.name, group.devices.map((device) => device.config.name)])).toEqual([
            ["Bad", ["Ventilator"]], ["Büro", ["Lampe", "PC"]], [undefined, ["Radio"]]
        ]);
    });

    it("finds all words in any order", () => {
        expect(matchesSearch("PC Büro Steckdose", "büro pc")).toBe(true);
        expect(matchesSearch("PC Büro Steckdose", "büro lampe")).toBe(false);
        expect(matchesSearch("PC Büro Steckdose", "")).toBe(true);
    });

    it("does not take the controller's 1970 for a change", () => {
        expect(lastChangeOf(aDevice("p", "PSS", {states: {onState: true}, changed: "1970-01-01T00:00:00Z"}))).toBeUndefined();
        expect(lastChangeOf(aDevice("p", "PSS", {states: {onState: true}, changed: "2026-12-21T18:41:00Z"}))).toBe("2026-12-21T18:41:00Z");
    });
});
