import {TYPES} from "@/lib/FieldConstants";
import type {Device} from "@/models/Device";

/**
 * The devices of a room that the app can show. A room can still list the id of a device that is gone
 * (removed in the official app, or an update that has not reached the rooms yet), so ids without a device are skipped.
 */
export const devicesOfLocation = (devices: Record<string, Device> | undefined, ids: string[] | undefined): Device[] =>
    (ids ?? [])
        .map((id) => devices?.[id])
        .filter((device): device is Device => device !== undefined && TYPES.includes(device.type));
