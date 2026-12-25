import {asRecord, asString, normalizeCapabilityId, withCapabilityPrefix} from "@/features/automation/ruleDraftSupport";

/** The controller's rules are written as nested functions: `{type, params}`. */
export type RuleFunction = {type: string, params: Record<string, unknown>};

export const constant = (value: unknown) => ({type: "Constant", value});

/** The devices of the original radio system count a switch-off time in tenths of a second, the others in seconds. */
export const timerUnits = (namespace: string | undefined): number => namespace?.startsWith("CosipDevices.") ? 10 : 1;

export const fn = (type: string, params: Record<string, unknown>): RuleFunction => ({type, params});

export const compare = (type: string, leftOp: unknown, rightOp: unknown): RuleFunction => fn(type, {leftOp, rightOp});

/** The value that came along with the event that set off the rule. */
export const eventValue = (property: string): RuleFunction => fn("GetEventProperty", {eventPropertyName: constant(property)});

/** The value a device has at the moment the rule runs. */
export const stateValue = (capabilityId: string, property: string): RuleFunction => fn("GetEntityStateProperty", {
    entityId: constant(withCapabilityPrefix(capabilityId)),
    targetPropertyName: constant(property)
});

export const readFunction = (value: unknown): RuleFunction | undefined => {
    const record = asRecord(value);
    const type = asString(record?.type);
    return type === undefined ? undefined : {type, params: asRecord(record?.params) ?? {}};
};

export const readConstant = (value: unknown): unknown => {
    const record = asRecord(value);
    return record?.type === "Constant" ? record.value : undefined;
};

/** Numbers sometimes arrive as text. */
export const readNumber = (value: unknown): number | undefined => {
    const raw = readConstant(value);
    if (typeof raw === "number") return raw;
    return typeof raw === "string" && raw.trim() !== "" && Number.isFinite(Number(raw)) ? Number(raw) : undefined;
};

/** Yes and no arrive as such or as "true" and "True". */
export const readTestValue = (value: unknown): boolean | number | undefined => {
    const raw = readConstant(value);
    if (typeof raw === "boolean") return raw;
    if (typeof raw === "string" && /^(true|false)$/i.test(raw)) return raw.toLowerCase() === "true";
    return readNumber(value);
};

export const readEventProperty = (value: unknown): string | undefined => {
    const call = readFunction(value);
    return call?.type === "GetEventProperty" ? asString(readConstant(call.params.eventPropertyName)) : undefined;
};

export const readStateProperty = (value: unknown): {source: string, property: string} | undefined => {
    const call = readFunction(value);
    if (call?.type !== "GetEntityStateProperty") return undefined;
    const source = asString(readConstant(call.params.entityId));
    const property = asString(readConstant(call.params.targetPropertyName));
    return source && property ? {source: normalizeCapabilityId(source), property} : undefined;
};
