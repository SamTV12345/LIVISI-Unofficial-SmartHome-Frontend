import {apiQueryClient} from "@/lib/api/openapiClient";
import {useAllThingsSelect} from "@/app/allThings";

export type ControllerDiagnostics = {
    cpu?: number,
    memory?: number,
    disk?: number
}

// Field names as reported by the SHC itself (SHCA uses cpuUsage/memoryUsage/diskUsage,
// the classic SHC uses CPULoad/memoryLoad) — same source the HA integration reads.
const DIAGNOSTIC_KEYS: [keyof ControllerDiagnostics, string[]][] = [
    ["cpu", ["cpuUsage", "CPULoad"]],
    ["memory", ["memoryUsage", "memoryLoad"]],
    ["disk", ["diskUsage", "diskLoad"]]
];

/**
 * Polls the live /device/states passthrough and extracts the SmartHome
 * Controller's CPU/RAM/disk usage (in percent). Returns undefined until the
 * first successful load; individual fields stay undefined when the SHC does
 * not report them. A failed poll keeps the last known values.
 */
export const useControllerDiagnostics = (pollMs = 30000) => {
    const controllerId = useAllThingsSelect((allThings) =>
        Object.values(allThings.devices ?? {}).find((device) => device.type === "SHC" || device.type === "SHCA")?.id
    );

    return apiQueryClient.useQuery("get", "/device/states", undefined, {
        enabled: controllerId !== undefined,
        refetchInterval: pollMs,
        staleTime: 0,
        select: (states): ControllerDiagnostics | undefined => {
            const state = states?.find((entry) => entry.id === controllerId)?.state;
            if (!state) {
                return undefined;
            }
            const next: ControllerDiagnostics = {};
            for (const [target, candidates] of DIAGNOSTIC_KEYS) {
                for (const key of candidates) {
                    const value = state[key]?.value;
                    if (typeof value === "number") {
                        next[target] = value;
                        break;
                    }
                }
            }
            return next;
        }
    }).data;
};
