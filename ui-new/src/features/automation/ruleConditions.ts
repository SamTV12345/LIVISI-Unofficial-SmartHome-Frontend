import type {CapabilityCatalog} from "@/features/automation/ruleDraftTypes";
import {askableStateOf, defaultTest, type StateTest} from "@/features/automation/ruleStates";
import {compare, constant, fn, readConstant, readFunction, readNumber, readStateProperty, readTestValue, stateValue} from "@/features/automation/ruleFunctions";
import {DEFAULT_DAY_MASK} from "@/features/automation/ruleDraftSupport";

type StateCondition = {kind: "state", source: string, property: string, test: Exclude<StateTest, {operator: "Changed"}>};
/** Minutes of the day. A span that ends before it starts goes on past midnight. */
type TimeCondition = {kind: "time", dayOfWeek: number, from: number, to: number};
export type ConditionDraft = StateCondition | TimeCondition;

const MINUTES_PER_DAY = 24 * 60;

const isBetween = (operand: unknown, from: number, to: number) => fn("InBetween", {operand, leftOp: constant(from), rightOp: constant(to)});

const now = () => fn("GetCurrentDateTime", {});

/** The same shape the original app writes, so both can read what the other one saved. */
export const buildCondition = (draft: ConditionDraft): unknown => {
    if (draft.kind === "time") {
        const minute = fn("GetMinuteOfDay", {dateTime: now()});
        const spans = draft.from <= draft.to
            ? [isBetween(minute, draft.from, draft.to)]
            : [isBetween(minute, draft.from, MINUTES_PER_DAY), isBetween(minute, 0, draft.to)];
        const today = compare("BitwiseAnd", fn("GetDayOfWeek", {dateTime: now()}), constant(draft.dayOfWeek));
        return compare("NotEqual", fn("And", {
            operand_1: compare("NotEqual", today, constant(0)),
            operand_2: fn("Or", Object.fromEntries(spans.map((span, index) => [`operand_${index + 1}`, span])))
        }), constant(false));
    }
    const value = stateValue(draft.source, draft.property);
    if (draft.test.operator === "Between") return compare("Equal", isBetween(value, draft.test.min, draft.test.max), constant(true));
    return compare(draft.test.operator, value, constant(draft.test.value));
};

const readTime = (left: unknown): TimeCondition | undefined => {
    const both = readFunction(left);
    if (both?.type !== "And") return undefined;
    const today = readFunction(readFunction(both.params.operand_1)?.params.leftOp);
    const dayOfWeek = today?.type === "BitwiseAnd" && readFunction(today.params.leftOp)?.type === "GetDayOfWeek" ? readNumber(today.params.rightOp) : undefined;
    const either = readFunction(both.params.operand_2);
    if (dayOfWeek === undefined || either?.type !== "Or") return undefined;

    const spans = Object.values(either.params).map((entry) => {
        const span = readFunction(entry);
        if (span?.type !== "InBetween" || readFunction(span.params.operand)?.type !== "GetMinuteOfDay") return undefined;
        const from = readNumber(span.params.leftOp);
        const to = readNumber(span.params.rightOp);
        return from === undefined || to === undefined ? undefined : {from, to};
    });
    const [first, second] = spans;
    if (!first) return undefined;
    if (spans.length === 1) return {kind: "time", dayOfWeek, ...first};
    // Two spans are one night when the first runs up to midnight and the second starts there.
    if (spans.length === 2 && second && first.to === MINUTES_PER_DAY && second.from === 0) return {kind: "time", dayOfWeek, from: first.from, to: second.to};
    return undefined;
};

/** `undefined` for a condition that this editor cannot show; it is then left as it is. */
export const readCondition = (raw: unknown): ConditionDraft | undefined => {
    const comparison = readFunction(raw);
    if (!comparison) return undefined;
    const {leftOp, rightOp} = comparison.params;

    if (comparison.type === "NotEqual" && readConstant(rightOp) === false) return readTime(leftOp);

    const between = readFunction(leftOp);
    if (comparison.type === "Equal" && between?.type === "InBetween" && readConstant(rightOp) === true) {
        const state = readStateProperty(between.params.operand);
        const min = readNumber(between.params.leftOp);
        const max = readNumber(between.params.rightOp);
        return state && min !== undefined && max !== undefined ? {kind: "state", ...state, test: {operator: "Between", min, max}} : undefined;
    }

    const state = readStateProperty(leftOp);
    const value = readTestValue(rightOp);
    if (!state || value === undefined) return undefined;
    if (comparison.type === "Equal") return {kind: "state", ...state, test: {operator: "Equal", value}};
    if ((comparison.type === "Greater" || comparison.type === "Less") && typeof value === "number") {
        return {kind: "state", ...state, test: {operator: comparison.type, value}};
    }
    return undefined;
};

export const newTimeCondition = (): ConditionDraft => ({kind: "time", dayOfWeek: DEFAULT_DAY_MASK, from: 22 * 60, to: 6 * 60});

export const newStateCondition = (catalog: CapabilityCatalog, source: string): ConditionDraft | undefined => {
    const info = askableStateOf(catalog.byId.get(source));
    const test = info && defaultTest(info);
    return info && test && test.operator !== "Changed" ? {kind: "state", source, property: info.property, test} : undefined;
};
