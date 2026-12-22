import {describe, expect, it} from "vitest";
import {homeAreas, homeOverview, homeScenarios, recentChanges} from "@/features/home/homeModel";
import {aDevice} from "@/test/devices";
import type {Interaction} from "@/models/Interaction";

describe("home at a glance", () => {
    it("counts what heats, what is on and what is open", () => {
        const overview = homeOverview([
            aDevice("c1", "VRCC", {room: "Wohnzimmer", states: {temperature: 20, setpointTemperature: 21}}),
            aDevice("c2", "VRCC", {room: "Bad", states: {temperature: 22, setpointTemperature: 21}}),
            aDevice("p1", "PSS", {states: {onState: true}}),
            aDevice("p2", "PSS", {states: {onState: false}}),
            aDevice("w1", "WDS", {states: {isOpen: true}}),
            aDevice("w2", "WDS", {states: {isOpen: false}}),
            aDevice("s", "WSD2", {states: {onState: true}}),
            aDevice("controller", "SHCA")
        ]);
        expect(overview).toMatchObject({heating: 1, on: 1, contacts: 2});
        expect(overview.climates.map((device) => device.id)).toEqual(["c2", "c1"]);
        expect(overview.openContacts.map((device) => device.id)).toEqual(["w1"]);
        expect(overview.switchables.map((device) => device.id)).toEqual(["p1", "p2"]);
    });

    it("tells the newest changes first, but not every tenth of a degree", () => {
        const changes = recentChanges([
            aDevice("door", "WDS", {states: {isOpen: false}, changed: "2026-12-21T18:42:00Z"}),
            aDevice("climate", "VRCC", {states: {temperature: 20}, changed: "2026-12-21T18:59:00Z"}),
            aDevice("plug", "PSS", {states: {onState: true}, changed: "2026-12-21T18:50:00Z"}),
            aDevice("never", "PSS", {states: {onState: false}, changed: "1970-01-01T00:00:00Z"})
        ], 5);
        expect(changes.map((change) => change.device.id)).toEqual(["plug", "door"]);
    });

    it("offers the scenarios that were chosen for the home page", () => {
        const scenario = (id: string, homeScreenVisible: string) => ({id, tags: {homeScreenVisible}}) as unknown as Interaction;
        expect(homeScenarios([scenario("a", "true"), scenario("b", "false")]).map((entry) => entry.id)).toEqual(["a"]);
    });
});

describe("homeAreas", () => {
    it("puts the devices into the parts of the home, in the order of the original app", () => {
        const areas = homeAreas([
            aDevice("holiday", "VariableActuator", {name: "Urlaub", states: {value: false}}),
            aDevice("pc", "PSS", {name: "PC", states: {onState: true}}),
            aDevice("garden", "PSSO", {name: "Garten", states: {onState: true}}),
            aDevice("door", "WDS", {name: "Haustür", states: {isOpen: false}}),
            aDevice("room", "VRCC", {name: "Raumklima", states: {temperature: 20}}),
            aDevice("valve", "RST", {name: "Heizkörper"}),
            aDevice("controller", "SHCA", {name: "Zentrale"})
        ]);
        expect(areas.map(({area, devices}) => [area, devices.map((device) => device.id)])).toEqual([
            ["climate", ["room"]], ["doors", ["door"]], ["outside", ["garden"]], ["energy", ["pc"]], ["states", ["holiday"]]
        ]);
    });
});
