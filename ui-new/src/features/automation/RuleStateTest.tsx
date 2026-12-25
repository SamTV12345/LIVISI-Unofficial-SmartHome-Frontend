import {useTranslation} from "react-i18next";
import {FIELD, Input} from "@/components/ui/TextInput";
import type {StateInfo, StateTest} from "@/features/automation/ruleStates";
import type {CapabilityOption} from "@/features/automation/ruleDraftTypes";
import {cn} from "@/lib/utils";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";

/** The room tells apart what the devices call the same, like the climate of every room. */
export const optionLabel = (option: CapabilityOption): string => option.room ? `${option.label} · ${option.room}` : option.label;

/** Names a sensor by what it measures instead of by its technical name. */
export const useStateLabel = () => {
    const {t} = useTranslation();
    return (option: CapabilityOption, info: StateInfo | undefined): string => {
        const place = [option.deviceName ?? option.label, option.room].filter(Boolean).join(" · ");
        return info?.kind === "number" ? `${t(`ui_new.rule_editor.measure_${info.property}`)}: ${place}` : place;
    };
};

type NumberFieldProps = {label: string, value: number, min: number, max: number, step: number, onChange: (value: number) => void};

const NumberField = ({label, value, onChange, ...range}: NumberFieldProps) =>
    <label className={LABEL}>
        {label}
        <Input type="number" inputMode="decimal" {...range} value={Number.isFinite(value) ? value : ""}
               onChange={(event) => onChange(event.target.value === "" ? Number.NaN : Number(event.target.value))}/>
    </label>;

type Props<T extends StateTest> = {
    info: StateInfo,
    test: T,
    /** A trigger tells what happens ("is opened"), a condition how things are ("is open"). */
    mood: "when" | "while",
    onChange: (test: T) => void
};

/** What is asked of a state: open or closed, above or below a value. */
export const RuleStateTest = <T extends StateTest>({info, test, mood, onChange}: Props<T>) => {
    const {t} = useTranslation();
    // `mood` decides which tests are offered, and "Changed" is only offered to a trigger.
    const change = (next: StateTest) => onChange(next as T);
    if (info.kind === "event") {
        const {limit, words} = info;
        return <div className="mt-3 grid gap-3 md:grid-cols-2">
            <label className={LABEL}>
                {t("ui_new.rule_editor.state_label")}
                <select className={cn(FIELD, "text-base")} value={test.operator} onChange={(event) => change(event.target.value === "Less" ? {operator: "Less", value: limit.start} : {operator: "Changed"})}>
                    <option value="Changed">{t(`ui_new.rule_editor.when_${words}_true`)}</option>
                    <option value="Less">{t("ui_new.rule_editor.when_motion_dark")}</option>
                </select>
            </label>
            {test.operator === "Less" && <NumberField label={t("ui_new.rule_editor.brightness_below")} min={0} max={100} step={1} value={test.value} onChange={(value) => change({operator: "Less", value})}/>}
        </div>;
    }

    const changed = mood === "when" && <option value="Changed">{t("ui_new.rule_editor.when_changed")}</option>;

    if (info.kind === "boolean") {
        return <label className={cn(LABEL, "mt-3 md:w-1/2 md:pr-1.5")}>
            {t("ui_new.rule_editor.state_label")}
            <select className={cn(FIELD, "text-base")} value={test.operator === "Equal" ? String(test.value) : "Changed"}
                    onChange={(event) => change(event.target.value === "Changed" ? {operator: "Changed"} : {operator: "Equal", value: event.target.value === "true"})}>
                <option value="true">{t(`ui_new.rule_editor.${mood}_${info.words}_true`)}</option>
                <option value="false">{t(`ui_new.rule_editor.${mood}_${info.words}_false`)}</option>
                {changed}
            </select>
        </label>;
    }

    const {min, max, step, unit, start} = info;
    const known = test.operator === "Greater" || test.operator === "Less" ? test.value : test.operator === "Between" ? test.min : start;
    const pick = (operator: string) => {
        if (operator === "Changed") change({operator});
        else if (operator === "Between") change({operator, min: known, max: Math.min(max, known + 10 * step)});
        else change({operator: operator as "Greater" | "Less", value: known});
    };
    return <div className="mt-3 grid gap-3 md:grid-cols-2">
        <label className={LABEL}>
            {t("ui_new.rule_editor.state_label")}
            <select className={cn(FIELD, "text-base")} value={test.operator} onChange={(event) => pick(event.target.value)}>
                <option value="Greater">{t(`ui_new.rule_editor.${mood}_above`)}</option>
                <option value="Less">{t(`ui_new.rule_editor.${mood}_below`)}</option>
                <option value="Between">{t(`ui_new.rule_editor.${mood}_between`)}</option>
                {test.operator === "Equal" && <option value="Equal">{t(`ui_new.rule_editor.${mood}_equal`)}</option>}
                {changed}
            </select>
        </label>
        {test.operator === "Between"
            ? <div className="grid grid-cols-2 gap-3">
                <NumberField label={t("ui_new.rule_editor.value_from", {unit})} value={test.min} {...{min, max, step}} onChange={(value) => change({...test, min: value})}/>
                <NumberField label={t("ui_new.rule_editor.value_to", {unit})} value={test.max} {...{min, max, step}} onChange={(value) => change({...test, max: value})}/>
            </div>
            : test.operator !== "Changed" && typeof test.value === "number" &&
                <NumberField label={t("ui_new.rule_editor.value", {unit})} value={test.value} {...{min, max, step}} onChange={(value) => change({...test, value})}/>}
    </div>;
};
