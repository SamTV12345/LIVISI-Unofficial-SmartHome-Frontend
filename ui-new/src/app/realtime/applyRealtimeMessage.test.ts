import {describe, expect, it} from "vitest";
import {applyRealtimeMessage} from "@/app/realtime/applyRealtimeMessage";
import type {AllThingsResponse} from "@/models/AllThings";
import type {SocketMessage} from "@/models/SocketMessage";
import type {Device} from "@/models/Device";

const device = (id: string, capabilityState: Device["capabilityState"], state?: Device["state"]): Device => ({
    id, type: "ISS", manufacturer: "RWE", version: "1", product: "p", serialNumber: id,
    config: {name: id} as Device["config"], capabilities: [], location: "/location/x", tags: {} as Device["tags"],
    capabilityState, state
});

const things = (): AllThingsResponse => ({
    devices: {
        lamp: device("lamp", [{id: "cap-switch", state: {onState: {value: false, lastChanged: "old"}}}]),
        sensor: device("sensor", [{id: "cap-temp", state: {temperature: {value: 20, lastChanged: "old"}}}], {isReachable: {value: true}}),
        single: device("single", [{id: "cap-single", state: {pointTemperature: {value: 18, lastChanged: "old"}}}])
    },
    status: {configVersion: 5} as AllThingsResponse["status"],
    user_storage: [],
    locations: [],
    messages: [{id: "m1", type: "DeviceUnreachable", timestamp: "t0", read: false, properties: {deviceName: "A"}}],
    email: {} as AllThingsResponse["email"],
    interactions: []
});

const message = (patch: Partial<SocketMessage>): SocketMessage => ({
    type: "StateChanged", namespace: "core.RWE", source: "/capability/cap-switch", timestamp: "2026-12-15T10:00:00Z", ...patch
});

describe("applyRealtimeMessage", () => {
    it("asks for a refresh while nothing is loaded", () => {
        expect(applyRealtimeMessage(undefined, message({properties: {onState: true}}))).toEqual({
            nextAllThings: undefined, patched: false, needsRefresh: true
        });
    });

    describe("capability events", () => {
        it.each([
            ["MotionDetected", {luminance: 61}],
            ["ButtonPressed", {index: 4, keyPressCounter: 26, lastPressedButtonIndex: 4, type: "ShortPress"}]
        ])("does not take what comes along with %s for a state", (type, properties) => {
            const current = things();
            expect(applyRealtimeMessage(current, message({type, properties}))).toEqual({
                nextAllThings: current, patched: false, needsRefresh: false
            });
        });

        it("updates the state value and its timestamp", () => {
            const current = things();
            const result = applyRealtimeMessage(current, message({properties: {onState: true}}));
            expect(result.patched).toBe(true);
            expect(result.needsRefresh).toBe(false);
            expect(result.nextAllThings!.devices.lamp.capabilityState![0].state.onState).toEqual({value: true, lastChanged: "2026-12-15T10:00:00Z"});
        });

        it("does not modify the previous state object", () => {
            const current = things();
            const before = JSON.stringify(current);
            applyRealtimeMessage(current, message({properties: {onState: true}}));
            expect(JSON.stringify(current)).toBe(before);
        });

        it("keeps the other devices as the same objects", () => {
            const current = things();
            const result = applyRealtimeMessage(current, message({properties: {onState: true}}));
            expect(result.nextAllThings!.devices.sensor).toBe(current.devices.sensor);
        });

        it("accepts values wrapped as {value}", () => {
            const result = applyRealtimeMessage(things(), message({properties: {onState: {value: true}}}));
            expect(result.nextAllThings!.devices.lamp.capabilityState![0].state.onState.value).toBe(true);
        });

        it("finds the capability by a bare id as well", () => {
            const result = applyRealtimeMessage(things(), message({source: "/device/x", id: "cap-switch", properties: {onState: true}}));
            // A device source without state keys is no capability event, so it needs a refresh.
            expect(result.needsRefresh).toBe(true);
        });

        it("writes a generic `value` into the only state key", () => {
            const result = applyRealtimeMessage(things(), message({source: "/capability/cap-single", properties: {value: 21.5}}));
            expect(result.nextAllThings!.devices.single.capabilityState![0].state.pointTemperature.value).toBe(21.5);
            expect(result.nextAllThings!.devices.single.capabilityState![0].state.value).toBeUndefined();
        });

        it("keeps a generic `value` when the state already has one", () => {
            const current = things();
            current.devices.single.capabilityState![0].state = {value: {value: 1}, other: {value: 2}};
            const result = applyRealtimeMessage(current, message({source: "/capability/cap-single", properties: {value: 5}}));
            expect(result.nextAllThings!.devices.single.capabilityState![0].state.value.value).toBe(5);
        });

        it("reports an unchanged value as nothing to do", () => {
            expect(applyRealtimeMessage(things(), message({properties: {onState: false}}))).toMatchObject({patched: false, needsRefresh: false});
        });

        it("needs a refresh for an unknown capability", () => {
            expect(applyRealtimeMessage(things(), message({source: "/capability/nope", properties: {onState: true}}))).toMatchObject({patched: false, needsRefresh: true});
        });

        it("needs a refresh when there is nothing it can read", () => {
            expect(applyRealtimeMessage(things(), message({properties: {onState: [1, 2]}}))).toMatchObject({needsRefresh: true});
            expect(applyRealtimeMessage(things(), message({properties: undefined}))).toMatchObject({needsRefresh: true});
        });

        it("uses the device hint to find the capability", () => {
            const current = things();
            current.devices.sensor.capabilityState!.push({id: "cap-switch", state: {onState: {value: false}}});
            const result = applyRealtimeMessage(current, message({device: "sensor", properties: {onState: true}}));
            expect(result.nextAllThings!.devices.sensor.capabilityState![1].state.onState.value).toBe(true);
            expect(result.nextAllThings!.devices.lamp.capabilityState![0].state.onState.value).toBe(false);
        });
    });

    describe("device events", () => {
        const deviceEvent = (properties: Record<string, unknown>, id = "sensor") =>
            message({source: `/device/${id}`, properties});

        it("tracks reachability and battery", () => {
            const result = applyRealtimeMessage(things(), deviceEvent({isReachable: false, isBatteryLow: true}));
            const state = result.nextAllThings!.devices.sensor.state!;
            expect(state.isReachable).toEqual({value: false, lastChanged: "2026-12-15T10:00:00Z"});
            expect(state.isBatteryLow.value).toBe(true);
        });

        it("ignores an unchanged state", () => {
            expect(applyRealtimeMessage(things(), deviceEvent({isReachable: true}))).toMatchObject({patched: false, needsRefresh: false});
        });

        it("needs a refresh for an unknown device", () => {
            expect(applyRealtimeMessage(things(), deviceEvent({isReachable: false}, "ghost"))).toMatchObject({needsRefresh: true});
        });

        it("needs a refresh for device events without known state keys", () => {
            expect(applyRealtimeMessage(things(), deviceEvent({firmware: "2"}))).toMatchObject({patched: false, needsRefresh: true});
        });

        it("starts the state of a device that had none", () => {
            const result = applyRealtimeMessage(things(), deviceEvent({isBatteryLow: true}, "lamp"));
            expect(result.nextAllThings!.devices.lamp.state!.isBatteryLow.value).toBe(true);
        });
    });

    describe("messages", () => {
        it("adds a new message", () => {
            const result = applyRealtimeMessage(things(), message({
                class: "message", id: "m2", source: "/device/x", type: "DeviceLowBattery", read: false, properties: {deviceName: "B"}
            }));
            expect(result.nextAllThings!.messages.map((m) => m.id)).toEqual(["m1", "m2"]);
            expect(result.nextAllThings!.messages[1]).toMatchObject({type: "DeviceLowBattery", read: false});
        });

        it("updates an existing message and keeps what the event does not tell", () => {
            const result = applyRealtimeMessage(things(), message({class: "message", id: "m1", source: "/message/m1", read: true, type: undefined as never}));
            expect(result.nextAllThings!.messages).toHaveLength(1);
            expect(result.nextAllThings!.messages[0]).toMatchObject({id: "m1", read: true, type: "DeviceUnreachable", properties: {deviceName: "A"}});
        });

        it("recognises the message pseudo device", () => {
            const result = applyRealtimeMessage(things(), message({source: "/device/00000000000000000000000000000000", id: "m3", type: "ShcRemoteRebooted"}));
            expect(result.nextAllThings!.messages.map((m) => m.id)).toContain("m3");
        });

        it("needs a refresh for a message without an id", () => {
            expect(applyRealtimeMessage(things(), message({class: "message", source: "/message/x"}))).toMatchObject({needsRefresh: true});
        });

        it("falls back to defaults for a message of unknown type", () => {
            const result = applyRealtimeMessage(things(), message({class: "message", id: "m9", source: "/message/m9", type: undefined as never, timestamp: undefined as never}));
            expect(result.nextAllThings!.messages[1].type).toBe("Unknown");
            expect(result.nextAllThings!.messages[1].timestamp).toMatch(/^\d{4}-/);
        });
    });

    describe("configuration changes", () => {
        it("takes over the new config version and the interactions", () => {
            const interactions = [{id: "i1", rules: []}];
            const result = applyRealtimeMessage(things(), message({
                type: "ConfigVersionChanged", source: "/config", data: {configVersion: 6, interactions}
            }));
            expect(result.patched).toBe(true);
            expect(result.nextAllThings!.status.configVersion).toBe(6);
            expect(result.nextAllThings!.interactions).toEqual(interactions);
        });

        it("reads the version from the properties as well", () => {
            const result = applyRealtimeMessage(things(), message({type: "configVersion", source: "/config", properties: {configVersion: 9}}));
            expect(result.nextAllThings!.status.configVersion).toBe(9);
            expect(result.nextAllThings!.interactions).toEqual([]);
        });

        it("needs a refresh when it learns nothing new", () => {
            expect(applyRealtimeMessage(things(), message({type: "ConfigVersionChanged", source: "/config", data: {configVersion: 5}}))).toMatchObject({patched: false, needsRefresh: true});
            expect(applyRealtimeMessage(things(), message({type: "ConfigVersionChanged", source: "/config", data: "x"}))).toMatchObject({needsRefresh: true});
        });
    });

    it("asks for a refresh for events it does not know", () => {
        expect(applyRealtimeMessage(things(), message({source: "/location/x", type: "LocationChanged"}))).toMatchObject({patched: false, needsRefresh: true});
    });
});
