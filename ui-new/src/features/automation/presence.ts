import type {AllThingsResponse} from "@/models/AllThings";
import type {Interaction, InteractionRule} from "@/models/Interaction";
import type {Device} from "@/models/Device";
import {newActionId} from "@/lib/api/controllerAction";
import {kindOf} from "@/features/devices/deviceModel";
import {minutesToTimeWithSeconds, timeInputToMinutes} from "@/features/automation/heatingAutomation";
import {asNumber, asRecord, asString, normalizeCapabilityId, withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";
import {constant, readConstant} from "@/features/automation/ruleFunctions";

/** A light and what switches it on and off. */
export type PresenceLight = {target: string, property: string, on: boolean | number, off: boolean | number};
/** Minutes of the day. */
export type PresenceSpan = {active: boolean, from: number, to: number};
export type Presence = {
    /** The capability of the controller that makes up the times. */
    source: string,
    lights: PresenceLight[],
    morning: PresenceSpan,
    evening: PresenceSpan,
    /** How often a light goes on within a span at most. */
    maxSwitchCount: number,
    /** Seconds a light stays on, somewhere between the two. */
    minOn: number,
    maxOn: number,
    /** Conditions such as a range of dates; they are kept as they are. */
    constraints: unknown[]
};
export type PresenceCandidate = {light: PresenceLight, name: string, room?: string, isLight: boolean};

const TEMPLATE = "VirtualResident";
const MORNING_TAG = "virtualResidentMorningTimespan";
const MINUTES_PER_DAY = 24 * 60;

/** What the original app does with every sort of light. The first capability that a device has counts. */
const SWITCHING: [type: string, property: string, on: boolean | number, off: boolean | number][] = [
    ["Brightness", "brightness", 100, 0],
    ["DimmerActuator", "dimLevel", 100, 0],
    ["SwitchActuator", "onState", true, false],
    ["BrightnessOnOff", "onOff", true, false]
];

const devicesOf = (things?: Pick<AllThingsResponse, "devices">): Device[] => Object.values(things?.devices ?? {});

/** Everything that can be switched like a lamp; what is known to be a light comes first. */
export const presenceCandidates = (things?: Pick<AllThingsResponse, "devices">): PresenceCandidate[] =>
    devicesOf(things).flatMap((device) => {
        for (const [type, property, on, off] of SWITCHING) {
            const capability = device.capabilityData?.find((entry) => entry.type === type);
            if (capability) {
                const isLight = ["lightSwitch", "dimmer", "hue"].includes(kindOf(device)) || device.tags?.typeCategory === "TCLightId";
                return [{light: {target: capability.id, property, on, off}, name: device.config.name, room: device.locationData?.config?.name, isLight}];
            }
        }
        return [];
    }).sort((a, b) => Number(b.isLight) - Number(a.isLight) || a.name.localeCompare(b.name));

export const presenceSource = (things?: Pick<AllThingsResponse, "devices">): string | undefined =>
    devicesOf(things).flatMap((device) => device.capabilityData ?? []).find((capability) => capability.type === TEMPLATE)?.id;

/** Times and numbers of the original app. */
export const newPresence = (things?: Pick<AllThingsResponse, "devices">): Presence | undefined => {
    const source = presenceSource(things);
    const candidates = presenceCandidates(things);
    if (!source || candidates.length === 0) return undefined;
    const lights = candidates.filter((candidate) => candidate.isLight);
    return {
        source,
        lights: (lights.length > 0 ? lights : candidates.slice(0, 1)).map((candidate) => candidate.light),
        morning: {active: true, from: 6 * 60, to: 8 * 60},
        evening: {active: true, from: 18 * 60, to: 23 * 60},
        maxSwitchCount: 1, minOn: 300, maxOn: 1800, constraints: []
    };
};

/**
 * Two rules for every light: the first is set off at a random time of a span and switches it on, the
 * second follows the first after a random while and switches it off.
 */
export const presenceRules = (presence: Presence, stored: InteractionRule[] = []): InteractionRule[] => {
    const trigger = (subtype: string, properties: Record<string, unknown>, tags?: Record<string, string>) =>
        ({type: "Custom", subtype, source: withCapabilityPrefix(presence.source), namespace: "core.RWE", properties, tags: tags ?? {}});
    return presence.lights.flatMap(({target, property, on, off}, index) => {
        const spans = [presence.morning, presence.evening].map((span) => ({...span, id: newActionId(), tags: (span === presence.morning ? {[MORNING_TAG]: "true"} : {}) as Record<string, string>})).filter((span) => span.active);
        const rule = (offset: number, triggers: unknown[], value: boolean | number): InteractionRule => ({
            id: stored[index * 2 + offset]?.id ?? newActionId(),
            conditionsEvaluationDelay: 0,
            triggers,
            constraints: presence.constraints,
            actions: [{id: newActionId(), type: "SetState", namespace: "core.RWE", target: withCapabilityPrefix(target), params: {[property]: constant(value)}}]
        });
        return [
            rule(0, spans.map(({id, from, to, tags}) => trigger("Initiator", {
                id, startTime: minutesToTimeWithSeconds(from), endTime: minutesToTimeWithSeconds(to), maxSwitchCount: presence.maxSwitchCount
            }, tags)), on),
            rule(1, spans.map(({id}) => trigger("Follower", {masterTriggerId: id, minDelayTime: presence.minOn, maxDelayTime: presence.maxOn})), off)
        ];
    });
};

export const presenceTags = {scenarioTemplateId: TEMPLATE, category: "SecurityId"};

const inactive = (from: number, to: number): PresenceSpan => ({active: false, from, to});

/** `undefined` when the rules are not the ones that this editor writes. */
export const readPresence = (interaction: Interaction): Presence | undefined => {
    const rules = interaction.rules ?? [];
    if (interaction.tags?.scenarioTemplateId !== TEMPLATE || rules.length === 0 || rules.length % 2 !== 0) return undefined;

    const read = rules.map((rule) => {
        const triggers = (rule.triggers ?? []).map((entry) => asRecord(entry));
        const action = rule.actions?.length === 1 ? rule.actions[0] : undefined;
        const [param, ...more] = Object.entries(action?.params ?? {});
        const value = readConstant(param?.[1]);
        if (!action?.target || !param || more.length > 0 || (typeof value !== "boolean" && typeof value !== "number")) return undefined;
        const subtypes = new Set(triggers.map((trigger) => asString(trigger?.subtype)));
        return subtypes.size === 1 ? {subtype: [...subtypes][0], triggers, target: normalizeCapabilityId(action.target), property: param[0], value} : undefined;
    });

    const lights: PresenceLight[] = [];
    for (let index = 0; index < read.length; index += 2) {
        const [on, off] = [read[index], read[index + 1]];
        if (on?.subtype !== "Initiator" || off?.subtype !== "Follower" || on.target !== off.target || on.property !== off.property) return undefined;
        lights.push({target: on.target, property: on.property, on: on.value, off: off.value});
    }

    const initiators = read[0]!.triggers;
    const span = (morning: boolean): PresenceSpan | undefined => {
        const found = initiators.find((trigger) => (asString(asRecord(trigger?.tags)?.[MORNING_TAG]) !== undefined) === morning);
        const properties = asRecord(found?.properties);
        const from = timeInputToMinutes(asString(properties?.startTime) ?? "");
        const to = timeInputToMinutes(asString(properties?.endTime) ?? "");
        return from === undefined || to === undefined ? undefined : {active: true, from, to: to === 0 ? MINUTES_PER_DAY : to};
    };
    const source = asString(initiators[0]?.source);
    const follower = asRecord(read[1]!.triggers[0]?.properties);
    if (!source) return undefined;
    return {
        source: normalizeCapabilityId(source),
        lights,
        morning: span(true) ?? inactive(6 * 60, 8 * 60),
        evening: span(false) ?? inactive(18 * 60, 23 * 60),
        maxSwitchCount: asNumber(asRecord(initiators[0]?.properties)?.maxSwitchCount) ?? 1,
        minOn: asNumber(follower?.minDelayTime) ?? 300,
        maxOn: asNumber(follower?.maxDelayTime) ?? 1800,
        constraints: rules[0].constraints ?? []
    };
};

export type PresenceProblem = "no_lights" | "no_span" | "span_order" | "overlap" | "on_order";

export const presenceProblem = ({lights, morning, evening, minOn, maxOn}: Presence): PresenceProblem | undefined => {
    if (lights.length === 0) return "no_lights";
    const spans = [morning, evening].filter((span) => span.active);
    if (spans.length === 0) return "no_span";
    if (spans.some((span) => span.from >= span.to)) return "span_order";
    if (spans.length === 2 && morning.from < evening.to && evening.from < morning.to) return "overlap";
    return minOn > maxOn || minOn <= 0 ? "on_order" : undefined;
};
