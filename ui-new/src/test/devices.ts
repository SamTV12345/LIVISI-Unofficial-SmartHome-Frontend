import type {AllThingsResponse} from "@/models/AllThings";
import type {Device} from "@/models/Device";

export type States = Record<string, unknown>;

type DeviceOptions = {
    name?: string,
    room?: string,
    /** The values by name; each is a capability of its own, called `<device>-<name>`. */
    states?: States,
    /** When the values changed. */
    changed?: string,
    /** What the device says about itself, e.g. `isReachable`. */
    state?: States
};

const withValue = (states: States, lastChanged?: string) =>
    Object.fromEntries(Object.entries(states).map(([key, value]) => [key, {value, lastChanged}]));

/** A device as `/api/all` delivers it. */
export const aDevice = (id: string, type: string, {name = id, room, states = {}, changed, state}: DeviceOptions = {}): Device => ({
    id,
    type,
    manufacturer: "RWE",
    version: "1.0",
    product: "CosipDevices.RWE",
    serialNumber: `sn-${id}`,
    location: room ? `/location/${room}` : "",
    config: {name, protocolId: "Cosip"},
    capabilities: Object.keys(states).map((key) => `/capability/${id}-${key}`),
    capabilityState: Object.entries(states).map(([key, value]) => ({id: `${id}-${key}`, state: withValue({[key]: value}, changed)})),
    ...(room && {locationData: {id: room, config: {id: room, name: room}}}),
    ...(state && {state: withValue(state, changed)})
}) as unknown as Device;

export const aHome = (devices: Device[], rest: Partial<AllThingsResponse> = {}): AllThingsResponse => ({
    devices: Object.fromEntries(devices.map((device) => [device.id, device])),
    locations: [...new Set(devices.flatMap((device) => device.locationData?.id ?? []))].map((id) => ({id, config: {id, name: id}})),
    messages: [],
    interactions: [],
    ...rest
}) as unknown as AllThingsResponse;
