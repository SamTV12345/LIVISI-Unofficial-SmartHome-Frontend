import type {SocketMessage} from "@/models/SocketMessage";

/** A device the controller found while searching; kept as it came, because it is sent back when the device is saved. */
export type DetectedDevice = Record<string, unknown> & {
    id: string,
    serialNumber?: string,
    type?: string,
    product?: string,
    version?: string,
    tags?: Record<string, string>,
    manufacturer?: string,
    config?: {name?: string} & Record<string, unknown>
};

export type DiscoveryFailure = {
    failureCode: string,
    type: string,
    manufacturer: string
};

export type DiscoveryState = {
    devices: DetectedDevice[],
    failures: DiscoveryFailure[]
};

export const initialDiscoveryState: DiscoveryState = {devices: [], failures: []};

const isRecord = (value: unknown): value is Record<string, unknown> =>
    typeof value === "object" && value !== null && !Array.isArray(value);

const eventType = (message: SocketMessage) => message.type.split("/").pop();

const text = (value: unknown) => (typeof value === "string" ? value : "");

/** The controller's internal state variables are found too; the original app never offers them. */
const isInternalDevice = (device: DetectedDevice) =>
    device.type === "VariableActuator" || (typeof device.product === "string" && device.product.startsWith("VariableActuator"));

/** Same rule as the original app: a device found again replaces the earlier one with its serial number. */
const withDevice = (devices: DetectedDevice[], found: DetectedDevice): DetectedDevice[] => {
    const key = found.serialNumber ?? found.id;
    const index = devices.findIndex((device) => (device.serialNumber ?? device.id) === key);
    if (index < 0) {
        return [...devices, found];
    }
    return devices.map((device, position) => (position === index ? found : device));
};

/** Applies what the controller reports during a search: found devices and failures; `reset` forgets both. */
export const reduceDiscovery = (state: DiscoveryState, message: SocketMessage | "reset"): DiscoveryState => {
    if (message === "reset") {
        return initialDiscoveryState;
    }
    switch (eventType(message)) {
        case "DeviceFound": {
            const data = message.data;
            if (!isRecord(data) || typeof data.id !== "string") {
                return state;
            }
            if (isInternalDevice(data as DetectedDevice)) {
                return state;
            }
            return {...state, devices: withDevice(state.devices, data as DetectedDevice)};
        }
        case "DeviceDiscoveryFailure": {
            const failure = {
                failureCode: text(message.properties?.failureCode),
                type: text(message.properties?.type),
                manufacturer: text(message.properties?.manufacturer)
            };
            return {...state, failures: [...state.failures, failure]};
        }
        default:
            return state;
    }
};

/** The Bluetooth devices check a PIN while they are included and report the result themselves. */
export const reportsOwnInclusion = (device: {product?: string}): boolean => device.product === "BLEDevices.Medion";

export type InclusionOutcome = "included" | "failed";

/**
 * What an event says about the inclusion of one device, if anything: the controller confirms the saved
 * configuration (ConfigurationChanged lists the device) or reports the inclusion state of the device.
 */
export const inclusionOutcome = (message: SocketMessage, deviceId: string): InclusionOutcome | undefined => {
    switch (eventType(message)) {
        case "ConfigurationChanged": {
            const devices = isRecord(message.data) ? message.data.devices : undefined;
            const listed = Array.isArray(devices) && devices.some((device) => isRecord(device) && device.id === deviceId);
            return listed ? "included" : undefined;
        }
        case "StateChanged": {
            if (message.source.split("/").pop() !== deviceId) {
                return undefined;
            }
            const state = message.properties?.deviceInclusionState;
            if (state === "Included") {
                return "included";
            }
            return state === "InclusionFailed" ? "failed" : undefined;
        }
        default:
            return undefined;
    }
};
