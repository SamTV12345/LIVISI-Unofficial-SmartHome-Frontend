import {Clock, ListChecks, Trash2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Button} from "@/components/ui/Button";
import {FIELD, Input} from "@/components/ui/TextInput";
import {minutesToTimeInput, timeInputToMinutes} from "@/features/automation/heatingAutomation";
import {buildCondition, newStateCondition, newTimeCondition, readCondition, type ConditionDraft} from "@/features/automation/ruleConditions";
import {DAY_MASK_OPTIONS, getDayMaskLabel} from "@/features/automation/ruleDraftSupport";
import type {CapabilityCatalog} from "@/features/automation/ruleDraftTypes";
import {askableStateOf} from "@/features/automation/ruleStates";
import {RuleStateTest, useStateLabel} from "@/features/automation/RuleStateTest";
import {cn} from "@/lib/utils";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";
const SELECT = cn(FIELD, "text-base");

type FieldsProps<K extends ConditionDraft["kind"]> = {
    condition: Extract<ConditionDraft, {kind: K}>,
    catalog: CapabilityCatalog,
    onChange: (condition: ConditionDraft) => void
};

const TimeFields = ({condition, onChange}: FieldsProps<"time">) => {
    const {t} = useTranslation();
    const days = DAY_MASK_OPTIONS.some((day) => day.value === condition.dayOfWeek)
        ? DAY_MASK_OPTIONS
        : [...DAY_MASK_OPTIONS, {value: condition.dayOfWeek, label: getDayMaskLabel(condition.dayOfWeek)}];
    const time = (key: "from" | "to") =>
        <label className={LABEL}>
            {t(`ui_new.rule_editor.time_${key}`)}
            <Input type="time" required value={minutesToTimeInput(condition[key])}
                   onChange={(event) => {
                       const minutes = timeInputToMinutes(event.target.value);
                       if (minutes !== undefined) onChange({...condition, [key]: minutes});
                   }}/>
        </label>;
    return <div className="grid gap-3 md:grid-cols-2">
        <div className="grid gap-3 sm:grid-cols-2">{time("from")}{time("to")}</div>
        <label className={LABEL}>
            {t("ui_new.rule_editor.days_label")}
            <select className={SELECT} value={condition.dayOfWeek} onChange={(event) => onChange({...condition, dayOfWeek: Number(event.target.value)})}>
                {days.map((day) => <option key={day.value} value={day.value}>{day.label}</option>)}
            </select>
        </label>
    </div>;
};

const StateFields = ({condition, catalog, onChange}: FieldsProps<"state">) => {
    const {t} = useTranslation();
    const label = useStateLabel();
    const info = askableStateOf(catalog.byId.get(condition.source));
    return <>
        <label className={LABEL}>
            {t("ui_new.rule_editor.sensor_label")}
            <select className={SELECT} value={condition.source} onChange={(event) => {
                const next = newStateCondition(catalog, event.target.value);
                if (next) onChange(next);
            }}>
                {catalog.askableSources.map((option) => <option key={option.id} value={option.id}>{label(option, askableStateOf(option))}</option>)}
            </select>
        </label>
        {info && <RuleStateTest info={info} test={condition.test} mood="while" onChange={(test) => onChange({...condition, test})}/>}
    </>;
};

type RuleConditionsProps = {constraints: unknown[], catalog: CapabilityCatalog, onChange: (constraints: unknown[]) => void};

/** "Only if …": all of it has to be true at the moment the rule wants to act. */
export const RuleConditions = ({constraints, catalog, onChange}: RuleConditionsProps) => {
    const {t} = useTranslation();
    const add = (condition: ConditionDraft | undefined) => condition && onChange([...constraints, buildCondition(condition)]);
    const firstSource = catalog.askableSources[0]?.id;

    return <div className="mt-3 space-y-3">
        {constraints.map((raw, index) => {
            const condition = readCondition(raw);
            // A device that is gone or a state this editor does not know: better left alone than shown as something else.
            const shown = condition?.kind === "time" || (condition && askableStateOf(catalog.byId.get(condition.source))?.property === condition.property) ? condition : undefined;
            const change = (next: ConditionDraft) => onChange(constraints.map((entry, at) => at === index ? buildCondition(next) : entry));
            return <div key={index} role="group" aria-label={t("ui_new.rule_editor.condition_number", {index: index + 1})} className="flex items-start gap-2 rounded-xl border p-3">
                <div className="min-w-0 flex-1">
                    {!shown && <p className="py-3 text-sm text-ink-soft">{t("ui_new.rule_editor.condition_readonly")}</p>}
                    {shown?.kind === "time" && <TimeFields condition={shown} catalog={catalog} onChange={change}/>}
                    {shown?.kind === "state" && <StateFields condition={shown} catalog={catalog} onChange={change}/>}
                </div>
                <button type="button" className="grid size-11 shrink-0 place-items-center rounded-xl text-alarm-text hover:bg-alarm"
                        aria-label={t("ui_new.rule_editor.remove_condition", {index: index + 1})}
                        onClick={() => onChange(constraints.filter((_, at) => at !== index))}>
                    <Trash2 size={14}/>
                </button>
            </div>;
        })}
        {constraints.length === 0 && <p className="text-sm text-ink-soft">{t("ui_new.rule_editor.no_conditions")}</p>}
        <div className="flex flex-wrap gap-2">
            {firstSource && <Button type="button" variant="outline" className="gap-2" onClick={() => add(newStateCondition(catalog, firstSource))}>
                <ListChecks size={16}/>{t("ui_new.rule_editor.add_state_condition")}
            </Button>}
            <Button type="button" variant="outline" className="gap-2" onClick={() => add(newTimeCondition())}>
                <Clock size={16}/>{t("ui_new.rule_editor.add_time_condition")}
            </Button>
        </div>
    </div>;
};
