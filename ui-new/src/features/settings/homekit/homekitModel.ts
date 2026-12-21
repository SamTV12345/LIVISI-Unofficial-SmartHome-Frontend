import type {components} from "@/lib/api/schema";

export type HomeKitDevice = components["schemas"]["ExposureDeviceDoc"];

export type DeviceKind = "light" | "contact" | "thermostat" | "switch";

/** What the person sees a device as; a light wins over a switch because a dimmer can be both. */
export const deviceKind = (device: HomeKitDevice): DeviceKind => {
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
    devices: HomeKitDevice[]
};

const byName = (a: HomeKitDevice, b: HomeKitDevice) => a.name.localeCompare(b.name);

/** Rooms in alphabetical order, the devices without a room at the end, devices by name. */
export const groupByRoom = (devices: HomeKitDevice[]): RoomGroup[] => {
    const rooms = new Map<string | null, HomeKitDevice[]>();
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

export const selectedCount = (devices: HomeKitDevice[]) => devices.filter((device) => device.selected).length;

/** The steps of the first set-up. No "reopen the pairing window" step: HAP needs no Home Hub, so
 * there is no multi-admin restriction to route around the way Matter's Alexa pairing has. */
export const WIZARD_STEPS = ["devices", "pair", "done"] as const;
export type WizardStep = (typeof WIZARD_STEPS)[number];

/** The set-up opens by itself while nothing is offered to HomeKit yet. */
export const startsWithSetup = (devices: HomeKitDevice[]) => selectedCount(devices) === 0;
