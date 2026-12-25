import type {AllThingsResponse} from "@/models/AllThings";
import type {Device} from "@/models/Device";
import {
    LEVEL_PROPERTIES,
    type CapabilityCatalog,
    type CapabilityOption,
    type LevelProperty
} from "@/features/automation/ruleDraftTypes";
import {askableStateOf, stateInfoOf} from "@/features/automation/ruleStates";
import {asString, normalizeCapabilityId, normalizeDeviceId} from "@/features/automation/ruleDraftSupport";

type DeviceCapabilityRecord = {
    id: string,
    type?: string,
    capabilityName?: string,
    deviceId?: string
};

const readTopLevelCapabilities = (allThings?: AllThingsResponse): Array<{id: string, type?: string, capabilityName?: string, deviceId?: string}> => {
    const topLevel = ((allThings as unknown as {
        capabilities?: Array<{id?: string, type?: string, config?: {name?: string}, device?: string}>
    })?.capabilities) ?? [];

    const results: Array<{id: string, type?: string, capabilityName?: string, deviceId?: string}> = [];
    for (const capability of topLevel) {
        const id = asString(capability.id);
        if (!id) continue;
        results.push({
            id,
            type: asString(capability.type),
            capabilityName: asString(capability.config?.name),
            deviceId: capability.device ? normalizeDeviceId(capability.device) : undefined
        });
    }
    return results;
};

export const buildCapabilityCatalog = (allThings?: AllThingsResponse): CapabilityCatalog => {
    const deviceById = new Map<string, Device>();
    const deviceNameById = new Map<string, string>();
    const capabilityRecords = new Map<string, DeviceCapabilityRecord>();
    const levelPropertyById = new Map<string, LevelProperty>();

    for (const device of Object.values(allThings?.devices ?? {}) as Device[]) {
        const deviceId = asString(device.id);
        if (!deviceId) continue;
        deviceById.set(deviceId, device);
        deviceNameById.set(deviceId, asString(device.config?.name) ?? deviceId);

        for (const capabilityState of (device.capabilityState ?? [])) {
            const property = LEVEL_PROPERTIES.find((key) => typeof capabilityState.state?.[key]?.value === "number");
            if (property) levelPropertyById.set(normalizeCapabilityId(capabilityState.id), property);
        }

        for (const capabilityData of (device.capabilityData ?? [])) {
            const capabilityId = asString(capabilityData.id);
            if (!capabilityId) continue;
            const previous = capabilityRecords.get(capabilityId);
            capabilityRecords.set(capabilityId, {
                id: capabilityId,
                type: asString(capabilityData.type) ?? previous?.type,
                capabilityName: asString(capabilityData.config?.name) ?? previous?.capabilityName,
                deviceId
            });
        }

        for (const capabilityRef of (device.capabilities ?? [])) {
            const capabilityId = normalizeCapabilityId(capabilityRef);
            if (!capabilityId) continue;
            const previous = capabilityRecords.get(capabilityId);
            capabilityRecords.set(capabilityId, {
                id: capabilityId,
                type: previous?.type,
                capabilityName: previous?.capabilityName,
                deviceId
            });
        }
    }

    for (const capability of readTopLevelCapabilities(allThings)) {
        const previous = capabilityRecords.get(capability.id);
        capabilityRecords.set(capability.id, {
            id: capability.id,
            type: capability.type ?? previous?.type,
            capabilityName: capability.capabilityName ?? previous?.capabilityName,
            deviceId: capability.deviceId ?? previous?.deviceId
        });
    }

    const options = Array.from(capabilityRecords.values())
        .map((record) => {
            const device = record.deviceId ? deviceById.get(record.deviceId) : undefined;
            const deviceName = record.deviceId ? deviceNameById.get(record.deviceId) : undefined;
            const capabilityName = record.capabilityName ?? record.id;
            const label = deviceName && capabilityName && capabilityName !== deviceName
                ? `${deviceName} (${capabilityName})`
                : (deviceName ?? capabilityName);

            return {
                id: record.id,
                label,
                type: record.type,
                deviceName,
                capabilityName,
                room: device?.locationData?.config?.name,
                use: device?.tags,
                internalState: (device?.tags as {internalStateId?: string} | undefined)?.internalStateId,
                namespace: device?.product ?? "core.RWE",
                levelProperty: levelPropertyById.get(record.id)
            } satisfies CapabilityOption;
        })
        .sort((left, right) => left.label.localeCompare(right.label, "de"));

    const byId = new Map(options.map((option) => [option.id, option] as const));

    const byType = (matcher: (type?: string) => boolean): CapabilityOption[] => options.filter((option) => matcher(option.type));

    const buttonSources = byType((type) => type === "PushButtonSensor");
    const calendarSources = byType((type) => type === "Calendar");
    const sunSources = byType((type) => type === "SunriseSunsetSensor");
    const switchTargets = byType((type) => type === "SwitchActuator" || type === "BooleanStateActuator");
    // A room climate sets all thermostats of its room; the original app offers nothing else either.
    const rooms = byType((type) => type === "RoomSetpoint");
    const setpointTargets = rooms.length > 0 ? rooms : byType((type) => type === "ThermostatActuator");
    const levelTargets = options.filter((option) => option.levelProperty !== undefined);
    // Only the shutters of the original radio system know the action that drives to a position.
    const shutterTargets = options.filter((option) => option.type === "RollerShutterActuator" && option.namespace?.startsWith("CosipDevices."));
    const notifyTargets = byType((type) => type === "PushNotificationActuator" || type === "SmsActuator" || type === "EmailActuator");

    return {
        options,
        byId,
        buttonSources: buttonSources.length > 0 ? buttonSources : options,
        calendarSources: calendarSources.length > 0 ? calendarSources : options,
        sunSources,
        stateSources: options.filter((option) => stateInfoOf(option) !== undefined),
        askableSources: options.filter((option) => askableStateOf(option) !== undefined),
        switchTargets: switchTargets.length > 0 ? switchTargets : options,
        setpointTargets: setpointTargets.length > 0 ? setpointTargets : options,
        levelTargets: levelTargets.length > 0 ? levelTargets : options,
        shutterTargets,
        notifyTargets: notifyTargets.length > 0 ? notifyTargets : options
    };
};
