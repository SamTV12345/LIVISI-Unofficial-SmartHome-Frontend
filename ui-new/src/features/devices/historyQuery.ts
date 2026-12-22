import type {Device} from "@/models/Device";

export const RANGES = {"24h": 24, "7d": 24 * 7, "30d": 24 * 30} as const;
export type RangeKey = keyof typeof RANGES;

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** Windows end at a multiple of this, so that pages opened shortly after another share an answer. */
const GRID = 5 * MINUTE;
const PAGE_SIZE = 2000;

/** The request for the measurements of a capability up to now. */
export const historyQuery = (device: Device, capabilityType: string, range: RangeKey, now: Date) => {
    const end = Math.ceil(now.getTime() / GRID) * GRID;
    return {
        params: {
            query: {
                entityId: `${device.manufacturer}.${device.type}.${device.serialNumber}.${capabilityType}`,
                start: new Date(end - RANGES[range] * HOUR).toISOString(),
                end: new Date(end).toISOString(),
                page: 1,
                pagesize: PAGE_SIZE,
                eventType: "StateChanged"
            }
        }
    };
};
