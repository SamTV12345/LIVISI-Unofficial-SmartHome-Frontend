import {newActionId} from "@/lib/api/controllerAction";
import {linkedDeviceIds} from "@/features/devices/deviceRelations";
import type {FullCapability} from "@/features/devices/pluginPages/useCapabilities";
import type {Device} from "@/models/Device";

const PRODUCT = "CosipDevices.RWE";
const RADIATOR = ["RST", "RST2"];

const thermostatsOf = (climate: Device, devices: Record<string, Device>): Device[] =>
    linkedDeviceIds(climate).flatMap((id) => devices[id] ?? [])
        .filter((device) => device.product === PRODUCT && (device.type === "WRT" || RADIATOR.includes(device.type)));

/** The room climates a heating circuit can follow: those with a thermostat that measures. */
export const climatesOf = (devices: Record<string, Device>): Device[] =>
    Object.values(devices).filter((device) => device.type === "VRCC" && thermostatsOf(device, devices).length > 0);

/** The sensor a valve listens to: the one of the room thermostat, else of the first radiator thermostat. */
export const temperatureSensorOf = (climate: Device, devices: Record<string, Device>): string | undefined => {
    const thermostats = thermostatsOf(climate, devices);
    const leading = thermostats.find((device) => device.type === "WRT") ?? thermostats[0];
    return leading?.capabilityData?.find((capability) => capability.type === "TemperatureSensor")?.id;
};

/** Which circuits (numbered from 1) each room climate has. */
export type CircuitAssignment = Record<string, number[]>;

/** The scenario the original app makes for the valves; it knows it again by its name and tag. */
export const circuitInteraction = (assignment: CircuitAssignment, valves: FullCapability[], devices: Record<string, Device>, now: Date) => {
    const created = now.toISOString();
    const pairs = Object.entries(assignment).flatMap(([climateId, circuits]) => {
        const sensor = devices[climateId] && temperatureSensorOf(devices[climateId], devices);
        return circuits.flatMap((circuit) => {
            const valve = valves.find((capability) => Number(capability.config.valveIndex) === circuit);
            return sensor && valve ? [{circuit, sensor, valve: valve.id}] : [];
        });
    });
    return {
        id: newActionId(),
        name: "FSC 8 Interaction",
        created,
        modified: created,
        freezeTime: 0,
        rules: pairs.sort((a, b) => a.circuit - b.circuit).map(({sensor, valve}) => ({
            id: newActionId(),
            triggers: [{type: "Event", eventType: "StateChanged", source: "/capability/" + sensor, conditions: []}],
            constraints: [],
            actions: [{id: newActionId(), type: "ControlValve", namespace: PRODUCT, target: "/capability/" + valve, params: {}}]
        })),
        tags: {uiManaged: "FSC8"}
    };
};
