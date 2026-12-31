import {Plus, X} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Segmented} from "@/components/ui/Segmented";
import {FIELD, Input} from "@/components/ui/TextInput";
import {ACTIONS, devicesFor, placeOf, type Action, type Candidate} from "@/features/automation/gatewayRules/gatewayRules";
import type {Interaction} from "@/models/Interaction";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";
const KINDS = Object.keys(ACTIONS) as Action["kind"][];

type Choices = {devices: Candidate[], scenarios: Interaction[]};
type ActionProps = Choices & {action: Action, onChange: (action: Action) => void};

type PickProps = {label: string, value: string, options: {id: string, name: string}[], onPick: (id: string) => void};

const Pick = ({label, value, options, onPick}: PickProps) => {
    const {t} = useTranslation();
    return <label className={LABEL}>
        {label}
        <select className={FIELD} required value={options.some(({id}) => id === value) ? value : ""} onChange={({target}) => onPick(target.value)}>
            <option value="" disabled>{t("ui_new.gateway_rules.choose")}</option>
            {options.map(({id, name}) => <option key={id} value={id}>{name}</option>)}
        </select>
    </label>;
};

const ActionFields = ({action, devices, scenarios, onChange}: ActionProps) => {
    const {t} = useTranslation();
    switch (action.kind) {
        case "switch":
        case "temperature": return <div className="grid gap-3 sm:grid-cols-2">
            <Pick
                label={t("ui_new.gateway_rules.device")}
                value={action.device}
                options={devicesFor(action.kind, devices).map((device) => ({id: device.id, name: placeOf(device)}))}
                onPick={(device) => onChange({...action, device})}
            />
            {action.kind === "switch"
                ? <div className="self-end"><Segmented<"on" | "off">
                    label={t("ui_new.gateway_rules.action_switch")}
                    value={action.on ? "on" : "off"}
                    onChange={(value) => onChange({...action, on: value === "on"})}
                    options={(["on", "off"] as const).map((value) => ({value, label: t(`ui_new.common.${value}`)}))}
                /></div>
                : <label className={LABEL}>
                    {t("ui_new.gateway_rules.celsius")}
                    <Input type="number" required min={6} max={30} step={0.5} defaultValue={action.celsius} onChange={({target}) => onChange({...action, celsius: target.valueAsNumber})}/>
                </label>}
        </div>;
        case "scenario": return <Pick
            label={t("ui_new.gateway_rules.scenario")}
            value={action.id}
            options={scenarios.map(({id, name}) => ({id, name: name ?? id}))}
            onPick={(id) => onChange({...action, id})}
        />;
        case "message": return <div className="space-y-2">
            <label className={LABEL}>
                {t("ui_new.gateway_rules.text")}
                <Input required maxLength={300} value={action.text} onChange={({target}) => onChange({...action, text: target.value})}/>
            </label>
            {(["push", "sms"] as const).map((way) => <label key={way} className="flex min-h-11 items-center gap-3">
                <input type="checkbox" className="size-5 accent-brand" checked={action[way]} onChange={({target}) => onChange({...action, [way]: target.checked})}/>
                {t(`ui_new.gateway_rules.${way}`)}
            </label>)}
        </div>;
    }
};

type ActionListProps = Choices & {title: string, hint?: string, actions: Action[], onChange: (actions: Action[]) => void};

/** What happens one after the other. */
export const ActionList = ({title, hint, actions, onChange, ...choices}: ActionListProps) => {
    const {t} = useTranslation();
    const replace = (index: number, action: Action) => onChange(actions.map((known, place) => place === index ? action : known));
    return <fieldset className="space-y-3">
        <legend className="mb-1 font-semibold">{title}</legend>
        {hint && <p className="text-sm text-ink-soft">{hint}</p>}
        {/* An action has no name of its own; changing its kind makes it another one. */}
        {actions.map((action, index) => <div key={`${index}-${action.kind}`} className="space-y-3 rounded-xl bg-surface-soft p-4">
            <div className="flex items-end gap-2">
                <label className={`${LABEL} flex-1`}>
                    {t("ui_new.gateway_rules.action")}
                    <select className={FIELD} value={action.kind} onChange={({target}) => replace(index, ACTIONS[target.value as Action["kind"]])}>
                        {KINDS.map((kind) => <option key={kind} value={kind}>{t(`ui_new.gateway_rules.action_${kind}`)}</option>)}
                    </select>
                </label>
                <button type="button" aria-label={t("ui_new.gateway_rules.action_remove")} className="grid size-12 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface"
                        onClick={() => onChange(actions.filter((_, place) => place !== index))}><X size={18} aria-hidden/></button>
            </div>
            <ActionFields {...choices} action={action} onChange={(changed) => replace(index, changed)}/>
        </div>)}
        <PrimaryButton onClick={() => onChange([...actions, ACTIONS.switch])}><Plus size={18} aria-hidden/>{t("ui_new.gateway_rules.action_add")}</PrimaryButton>
    </fieldset>;
};
