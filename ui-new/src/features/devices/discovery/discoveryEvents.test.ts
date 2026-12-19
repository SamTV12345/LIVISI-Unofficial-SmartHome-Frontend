import {describe, expect, it} from "vitest";
import type {SocketMessage} from "@/models/SocketMessage";
import {initialDiscoveryState, inclusionOutcome, reduceDiscovery} from "@/features/devices/discovery/discoveryEvents";

const event = (type: string, extra: Partial<SocketMessage> = {}): SocketMessage =>
    ({type, namespace: "core.RWE", source: "/device/shc", timestamp: "2026-01-01T00:00:00Z", ...extra}) as SocketMessage;

describe("discovery events", () => {
    it("a found device is listed once per serial number, the newer report replaces the older", () => {
        const first = reduceDiscovery(initialDiscoveryState, event("DeviceFound", {data: {id: "a", serialNumber: "S1", type: "PSS"}}));
        const again = reduceDiscovery(first, event("DeviceFound", {data: {id: "b", serialNumber: "S1", type: "PSS"}}));
        const other = reduceDiscovery(again, event("DeviceFound", {data: {id: "c", serialNumber: "S2"}}));
        expect(again.devices.map((device) => device.id)).toEqual(["b"]);
        expect(other.devices.map((device) => device.id)).toEqual(["b", "c"]);
    });

    it("the controller's internal state variables are not offered, like in the original app", () => {
        const state = reduceDiscovery(initialDiscoveryState, event("DeviceFound", {data: {id: "v", serialNumber: "V1", type: "VariableActuator", product: "VariableActuator.RWE"}}));
        expect(state).toBe(initialDiscoveryState);
    });

    it("an event without a device id changes nothing", () => {
        expect(reduceDiscovery(initialDiscoveryState, event("DeviceFound", {data: {}}))).toBe(initialDiscoveryState);
    });

    it("the controller says whether the search is running", () => {
        const on = reduceDiscovery(initialDiscoveryState, event("DeviceDiscoveryStatusChanged", {properties: {active: true}}));
        const off = reduceDiscovery(on, event("DeviceDiscoveryStatusChanged", {properties: {active: false}}));
        expect([on.active, off.active]).toEqual([true, false]);
    });

    it("a failure is kept with its code, device type and manufacturer", () => {
        const state = reduceDiscovery(initialDiscoveryState, event("DeviceDiscoveryFailure", {properties: {failureCode: "MaximumNumberOfDevicesReached", type: "PSS", manufacturer: "RWE"}}));
        expect(state.failures).toEqual([{failureCode: "MaximumNumberOfDevicesReached", type: "PSS", manufacturer: "RWE"}]);
    });

    it("other events leave the state alone", () => {
        expect(reduceDiscovery(initialDiscoveryState, event("StateChanged"))).toBe(initialDiscoveryState);
    });

    it("the inclusion is confirmed by the configuration or by the device's own state, and only for that device", () => {
        expect(inclusionOutcome(event("ConfigurationChanged", {data: {devices: [{id: "a"}]}}), "a")).toBe("included");
        expect(inclusionOutcome(event("ConfigurationChanged", {data: {devices: [{id: "b"}]}}), "a")).toBeUndefined();
        expect(inclusionOutcome(event("StateChanged", {source: "/device/a", properties: {deviceInclusionState: "Included"}}), "a")).toBe("included");
        expect(inclusionOutcome(event("StateChanged", {source: "/device/a", properties: {deviceInclusionState: "InclusionFailed"}}), "a")).toBe("failed");
        expect(inclusionOutcome(event("StateChanged", {source: "/device/x", properties: {deviceInclusionState: "InclusionFailed"}}), "a")).toBeUndefined();
    });
});
