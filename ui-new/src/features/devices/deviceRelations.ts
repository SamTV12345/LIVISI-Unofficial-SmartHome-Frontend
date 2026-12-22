import type {Device} from "@/models/Device";
import type {Interaction} from "@/models/Interaction";

export type StateRow = {
    capabilityId: string,
    capabilityName: string,
    key: string,
    value: unknown,
    lastChanged?: string
};

/** Every single value the device reports, the newest change first. */
export const stateRows = (device: Device): StateRow[] => {
    const names = new Map((device.capabilityData ?? []).map((capability) => [capability.id, capability.config?.name]));
    return (device.capabilityState ?? [])
        .flatMap((capability) => Object.entries(capability.state ?? {}).map(([key, raw]) => {
            const state = raw as {value?: unknown, lastChanged?: string};
            return {capabilityId: capability.id, capabilityName: names.get(capability.id) ?? capability.id, key, value: state.value, lastChanged: state.lastChanged};
        }))
        .sort((a, b) => (b.lastChanged ?? "").localeCompare(a.lastChanged ?? ""));
};

/** The automations that do something with the device. */
export const automationsOf = (interactions: Interaction[], device: Device): Interaction[] => {
    const targets = [`/device/${device.id}`, ...(device.capabilityState ?? []).map((capability) => `/capability/${capability.id}`)];
    return interactions.filter((interaction) => (interaction.rules ?? []).some((rule) => (rule.actions ?? []).some((action) => {
        const tagged = action.tags?.deviceBySelected ?? "";
        return targets.some((target) => action.target?.includes(target)) || tagged.split("/").pop() === device.id;
    })));
};

/** The ids of the devices behind a device, e.g. the radiators of a room climate. The controller sends a list or a text with commas. */
export const linkedDeviceIds = (device: Device): string[] => {
    const raw = device.config?.underlyingDeviceIds as string[] | string | undefined;
    const ids = Array.isArray(raw) ? raw : (raw ?? "").split(",");
    return ids.map((id) => id.trim()).filter(Boolean);
};
