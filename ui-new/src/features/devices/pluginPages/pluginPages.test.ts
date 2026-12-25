import {describe, expect, it} from "vitest";
import {circuitInteraction, climatesOf} from "@/features/devices/pluginPages/heatingCircuits";
import {formatPin} from "@/features/devices/pluginPages/CodeForms";
import {measuredSeconds} from "@/features/devices/pluginPages/HardwarePages";
import {formatMac, isIpAddress} from "@/features/devices/pluginPages/NetworkForms";
import type {TariffSpec} from "@/features/devices/pluginPages/pluginForm";
import {currentTariff, isPriceInput, parsePrice, startOf, storedPrice, tariffParams} from "@/features/devices/pluginPages/tariff";
import type {Device} from "@/models/Device";
import type {SocketMessage} from "@/models/SocketMessage";

const now = new Date("2026-12-25T10:00:00Z");
const meter: TariffSpec = {action: "SetTariff", product: "PowerControl.RWE/2.0", sensor: "EnergyConsumptionSensor", sensorParam: "CapabilityId", fields: []};

describe("tariffs of the plugin pages", () => {
    it("takes the tariff that has started last, not one that starts in the future", () => {
        const tariff = JSON.stringify([
            {StartDate: "2026-01-01T00:00:00Z", Tariff: 0.3}, {StartDate: "2026-06-01T00:00:00Z", Tariff: 0.35}, {StartDate: "2027-01-01T00:00:00Z", Tariff: 0.4}
        ]);
        expect(currentTariff({resultCode: "Success", properties: {tariff}}, now)?.Tariff).toBe(0.35);
        expect(currentTariff({resultCode: "UnexpectedFailure", properties: {tariff}}, now)).toBeUndefined();
        expect(currentTariff({properties: {tariff: "{broken"}}, now)).toBeUndefined();
        expect(currentTariff({properties: null}, now)).toBeUndefined();
    });

    it("reads prices with comma or point and only lets prices be typed", () => {
        expect(parsePrice("0,3512")).toBe(0.3512);
        expect(parsePrice(",")).toBeUndefined();
        expect(["0,3512", "", "9"].every((value) => isPriceInput(value, "kwh"))).toBe(true);
        expect(["12", "0,35123", "a"].some((value) => isPriceInput(value, "kwh"))).toBe(false);
        expect(isPriceInput("1234,56", "month")).toBe(true);
        expect(storedPrice({Prepayment: {Amount: 80}}, {param: "Prepayment", label: "", unit: "month", from: "Prepayment"})).toBe("80");
    });

    it("sends capability, start and prices under the names of the plugin", () => {
        const start = startOf("2026-12-26", meter, now);
        expect(tariffParams(meter, "c1", start, {Tariff: 0.35})).toEqual({CapabilityId: "c1", StartDate: "2026-12-26T00:00:00.000Z", Tariff: 0.35});
        expect(startOf("2026-12-25", {...meter, product: undefined}, now)).toBe("2026-12-25T10:10:00.000Z");
    });
});

describe("input of the plugin pages", () => {
    it("formats PIN and MAC address while they are typed", () => {
        expect(formatPin("ab1 234")).toBe("AB1-234");
        expect(formatPin("ab1")).toBe("AB1");
        expect(formatMac("001a2b3c4d5e99")).toBe("00:1A:2B:3C:4D:5E");
        expect([isIpAddress("10.0.0.43"), isIpAddress("10.0.0.256"), isIpAddress("10.0.0")]).toEqual([true, false, false]);
    });

    it("reads the way of a shutter only from its own actuator and the right step", () => {
        const event = (properties: object, source = "/capability/s1") =>
            ({type: "RollerShutterCalibrated", namespace: "", source, timestamp: "", properties}) as unknown as SocketMessage;
        expect(measuredSeconds(event({calibrationStep: "MeasuredFullDown", value: "234"}), "s1", "MeasuredFullDown")).toBe(23);
        expect(measuredSeconds(event({calibrationStep: "MeasuredFullUp", value: "234"}), "s1", "MeasuredFullDown")).toBeUndefined();
        expect(measuredSeconds(event({calibrationStep: "MeasuredFullDown", value: "234"}, "/capability/other"), "s1", "MeasuredFullDown")).toBeUndefined();
    });
});

describe("heating circuits", () => {
    const thermostat = (id: string, type: string) =>
        ({id, type, product: "CosipDevices.RWE", config: {}, capabilityData: [{id: id + "-t", type: "TemperatureSensor"}]});
    const devices = {
        radiator: thermostat("radiator", "RST2"),
        wall: thermostat("wall", "WRT"),
        climate: {id: "climate", type: "VRCC", config: {underlyingDeviceIds: "radiator,wall"}},
        empty: {id: "empty", type: "VRCC", config: {underlyingDeviceIds: ""}}
    } as unknown as Record<string, Device>;

    it("offers only room climates with a thermostat", () => {
        expect(climatesOf(devices).map((climate) => climate.id)).toEqual(["climate"]);
    });

    it("lets every valve follow the room thermostat, in the order of the circuits", () => {
        const valves = [2, 1].map((valveIndex) => ({id: "v" + valveIndex, type: "ValveActuator", config: {valveIndex}}));
        const interaction = circuitInteraction({climate: [2, 1]}, valves, devices, now);
        expect(interaction).toMatchObject({name: "FSC 8 Interaction", tags: {uiManaged: "FSC8"}});
        expect(interaction.rules.map((rule) => [rule.triggers[0].source, rule.actions[0].target]))
            .toEqual([["/capability/wall-t", "/capability/v1"], ["/capability/wall-t", "/capability/v2"]]);
    });
});
