import type {components} from "@/lib/api/schema";

export type MatterDevice = components["schemas"]["ExposureDeviceDoc"];

export type DeviceKind = "light" | "contact" | "thermostat" | "switch";

/** What the person sees a device as; a light wins over a switch because a dimmer can be both. */
export const deviceKind = (device: MatterDevice): DeviceKind => {
    if (device.abilities.includes("light")) {
        return "light";
    }
    if (device.abilities.includes("contact")) {
        return "contact";
    }
    return device.abilities.includes("thermostat") ? "thermostat" : "switch";
};

export type RoomGroup = {
    /** `null` for devices without a room; shown last. */
    room: string | null,
    devices: MatterDevice[]
};

const byName = (a: MatterDevice, b: MatterDevice) => a.name.localeCompare(b.name);

/** Rooms in alphabetical order, the devices without a room at the end, devices by name. */
export const groupByRoom = (devices: MatterDevice[]): RoomGroup[] => {
    const rooms = new Map<string | null, MatterDevice[]>();
    for (const device of devices) {
        const room = device.room?.trim() ? device.room : null;
        rooms.set(room, [...(rooms.get(room) ?? []), device]);
    }
    return [...rooms.entries()]
        .map(([room, inRoom]) => ({room, devices: [...inRoom].sort(byName)}))
        .sort((a, b) => {
            if (a.room === null || b.room === null) {
                return a.room === b.room ? 0 : a.room === null ? 1 : -1;
            }
            return a.room.localeCompare(b.room);
        });
};

export const selectedCount = (devices: MatterDevice[]) => devices.filter((device) => device.selected).length;

/** The steps of the first set-up. */
export const WIZARD_STEPS = ["devices", "pair", "done"] as const;
export type WizardStep = (typeof WIZARD_STEPS)[number];

/** The set-up opens by itself while nothing is offered to Matter yet. */
export const startsWithSetup = (devices: MatterDevice[]) => selectedCount(devices) === 0;
