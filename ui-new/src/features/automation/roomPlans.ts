import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import {newActionId} from "@/lib/api/controllerAction";
import {applyHeatingSchedulesToInteraction, type HeatingDaySchedule} from "@/features/automation/heatingAutomation";
import {compare, constant, eventValue, readFunction, readStateProperty, stateValue} from "@/features/automation/ruleFunctions";
import {asRecord, asString, normalizeCapabilityId, withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";

export type RoomPlace = {id: string, name: string, climate: string, windows: {id: string, name: string}[]};

/** The names under which the original app finds its own scenarios again. */
const WINDOW_REDUCTION = "WindowReduction";
const HEATING_ROOM = "HeatingRoom";
const TEMPLATE_TAG = "scenarioTemplateId";
const ROOM_TAG = "locationId";
const CLIMATE_CATEGORY = {category: "ClimateId"};

/** The rooms whose heating can be controlled, with the windows and doors that have a sensor. */
export const climateRooms = (things?: Pick<AllThingsResponse, "devices">): RoomPlace[] => {
    const devices = Object.values(things?.devices ?? {});
    return devices.flatMap((device) => {
        const climate = device.capabilityData?.find((capability) => capability.type === "RoomSetpoint");
        // Without a thermostat the climate of a room is only an empty shell.
        if (!climate || !device.location || device.config.underlyingDeviceIds?.length === 0) return [];
        const windows = devices.filter((other) => other.location === device.location).flatMap((other) =>
            (other.capabilityData ?? []).filter((capability) => capability.type === "WindowDoorSensor").map((capability) => ({id: capability.id, name: other.config.name})));
        return [{id: device.location.split("/").pop()!, name: device.locationData?.config?.name ?? device.config.name, climate: climate.id, windows}];
    }).sort((a, b) => a.name.localeCompare(b.name));
};

export const isWindowReduction = (interaction: Interaction): boolean => interaction.tags?.[TEMPLATE_TAG] === WINDOW_REDUCTION;

/** One scenario per room is enough: a second one would only do the same again. */
export const roomsForWindowReduction = (rooms: RoomPlace[], interactions: Interaction[] = []): RoomPlace[] => {
    const taken = new Set(interactions.filter(isWindowReduction).map((interaction) => interaction.tags?.[ROOM_TAG]));
    return rooms.filter((room) => room.windows.length > 0 && !taken.has(room.id));
};

export type WindowReduction = {windows: string[], climates: string[]};

/**
 * As soon as a window is opened the heating is turned down, and it goes on when all of them are closed.
 * The tags tell the original app which triggers and conditions belong together.
 */
export const windowReductionRules = ({windows, climates}: WindowReduction, stored: InteractionRule[] = []): InteractionRule[] => {
    const group = () => ({groupedUid: newActionId(), deviceByDeviceSelected: "false"});
    const triggers = (conditions: unknown[]) => {
        const tags = group();
        return windows.map((id) => ({type: "Event", eventType: "StateChanged", source: withCapabilityPrefix(id), conditions, tags}));
    };
    const reduce = (on: boolean) => {
        const tags = group();
        return climates.map((id) => ({
            id: newActionId(), type: "SetState", namespace: "core.RWE", target: withCapabilityPrefix(id), params: {windowReductionActive: constant(on)}, tags
        }));
    };
    const closed = group();
    const keep = (index: number) => ({id: stored[index]?.id ?? newActionId(), conditionsEvaluationDelay: stored[index]?.conditionsEvaluationDelay ?? 0});
    return [
        {...keep(0), triggers: triggers([compare("Equal", eventValue("isOpen"), constant(true))]), constraints: [], actions: reduce(true)},
        {
            ...keep(1), triggers: triggers([]),
            constraints: windows.map((id) => ({...compare("Equal", stateValue(id, "isOpen"), constant(false)), tags: closed})),
            actions: reduce(false)
        }
    ];
};

const sourcesOf = (values: unknown[] | undefined, key: "source" | "target"): string[] =>
    (values ?? []).flatMap((value) => {
        const link = asString(asRecord(value)?.[key]);
        return link ? [normalizeCapabilityId(link)] : [];
    });

/** `undefined` when somebody has changed the rules by hand; they are then shown as ordinary rules. */
export const readWindowReduction = (interaction: Interaction): WindowReduction | undefined => {
    const [open, close, ...more] = interaction.rules ?? [];
    if (!isWindowReduction(interaction) || !open || !close || more.length > 0) return undefined;
    const windows = sourcesOf(open.triggers, "source");
    const climates = sourcesOf(open.actions, "target");
    const same = (a: string[], b: string[]) => a.length === b.length && a.every((id) => b.includes(id));
    const reduces = (rule: InteractionRule, on: boolean) => (rule.actions ?? []).every((action) => asRecord(action.params?.windowReductionActive)?.value === on);
    const asked = (close.constraints ?? []).map((constraint) => readStateProperty(readFunction(constraint)?.params.leftOp)?.source ?? "");
    const untouched = reduces(open, true) && reduces(close, false) && !open.constraints?.length
        && same(windows, sourcesOf(close.triggers, "source")) && same(windows, asked) && same(climates, sourcesOf(close.actions, "target"));
    return untouched ? {windows, climates} : undefined;
};

export const windowReductionFor = (room: RoomPlace): Pick<Interaction, "rules" | "tags"> => ({
    rules: windowReductionRules({windows: room.windows.map((window) => window.id), climates: [room.climate]}),
    tags: {[TEMPLATE_TAG]: WINDOW_REDUCTION, [ROOM_TAG]: room.id, ...CLIMATE_CATEGORY}
});

const WORKDAYS = 62;
const WEEKEND = 65;
const EVERY_DAY = 127;

/** How finely a heating plan tells the days apart; the days are bits, Sunday is 1. */
export const DAY_SPLITS = {
    same: [EVERY_DAY],
    weekend: [WORKDAYS, WEEKEND],
    single: [2, 4, 8, 16, 32, 64, 1]
} as const;
export type DaySplit = keyof typeof DAY_SPLITS;

export const daySplitOf = (schedules: HeatingDaySchedule[]): DaySplit | undefined => {
    const masks = schedules.map((schedule) => schedule.dayMask).sort((a, b) => a - b).join();
    return (Object.keys(DAY_SPLITS) as DaySplit[]).find((split) => [...DAY_SPLITS[split]].sort((a, b) => a - b).join() === masks);
};

/** Every new group of days starts with what was planned for (the first of) these days so far. */
export const splitDays = (schedules: HeatingDaySchedule[], split: DaySplit): HeatingDaySchedule[] =>
    DAY_SPLITS[split].flatMap((dayMask) => {
        const before = schedules.find((schedule) => (schedule.dayMask & dayMask) !== 0) ?? schedules[0];
        return before ? [{...before, dayMask, periods: before.periods.map((period) => ({...period, id: `${dayMask}-${period.id}`}))}] : [];
    });

/** The original app starts with 20 °C as well; the warm time is only there to be adjusted. */
export const heatingPlanFor = (room: RoomPlace, calendar: string | undefined): Pick<Interaction, "rules" | "tags"> => {
    const schedule = (dayMask: number, startMinutes: number): HeatingDaySchedule => ({
        dayMask, baseTemperature: 18, targetCapability: withCapabilityPrefix(room.climate),
        triggerSource: calendar && withCapabilityPrefix(calendar),
        periods: [{id: `${dayMask}`, startMinutes, endMinutes: 22 * 60, temperature: 21}]
    });
    const empty: Interaction = {id: "", created: "", modified: "", rules: [], tags: {[TEMPLATE_TAG]: HEATING_ROOM, ...CLIMATE_CATEGORY}};
    const {rules, tags} = applyHeatingSchedulesToInteraction(empty, [schedule(WORKDAYS, 6 * 60), schedule(WEEKEND, 8 * 60)]);
    return {rules, tags};
};
