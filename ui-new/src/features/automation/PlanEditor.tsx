import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {FIELD, Input} from "@/components/ui/TextInput";
import {Checks, WindowReductionEditor} from "@/features/automation/WindowReductionEditor";
import {DurationField} from "@/features/automation/DurationField";
import {minutesToTimeInput, timeInputToMinutes} from "@/features/automation/heatingAutomation";
import {insideClimates, mouldTargets, outsideSensors, type MouldProtection} from "@/features/automation/mouldProtection";
import {presenceCandidates, type Presence, type PresenceSpan} from "@/features/automation/presence";
import type {Plan} from "@/features/automation/plans";
import type {Device} from "@/models/Device";
import {cn} from "@/lib/utils";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";
const HEADING = "text-xl font-semibold tracking-tight";
const END_OF_DAY = 24 * 60;

const Span = ({name, span, onChange}: {name: string, span: PresenceSpan, onChange: (span: PresenceSpan) => void}) => {
    const {t} = useTranslation();
    const time = (key: "from" | "to") => <label className={LABEL}>
        {t(`ui_new.rule_editor.time_${key}`)}
        <Input type="time" required disabled={!span.active} value={span[key] === END_OF_DAY ? "23:59" : minutesToTimeInput(span[key])} onChange={(event) => {
            const minutes = timeInputToMinutes(event.target.value);
            if (minutes !== undefined) onChange({...span, [key]: key === "to" && minutes === END_OF_DAY - 1 ? END_OF_DAY : minutes});
        }}/>
    </label>;
    return <fieldset className="rounded-xl border p-4">
        <label className="flex min-h-11 items-center gap-3 font-semibold text-ink">
            <input type="checkbox" className="size-5 accent-brand" checked={span.active} onChange={(event) => onChange({...span, active: event.target.checked})}/>
            {name}
        </label>
        <div role="group" aria-label={name} className="mt-2 grid grid-cols-2 gap-3">{time("from")}{time("to")}</div>
    </fieldset>;
};

const PresenceEditor = ({value, onChange}: {value: Presence, onChange: (value: Presence) => void}) => {
    const {t} = useTranslation();
    const candidates = presenceCandidates(useAllThings());
    const known = new Map([...value.lights, ...candidates.map((candidate) => candidate.light)].map((light) => [light.target, light]));
    return <div className="space-y-6">
        <p className="text-ink-soft">{t("ui_new.presence.explanation")}</p>
        <Checks legend={t("ui_new.presence.lights")} chosen={value.lights.map((light) => light.target)}
                entries={candidates.map(({light, name, room}) => ({id: light.target, name: room ? `${name} · ${room}` : name}))}
                onChange={(chosen) => onChange({...value, lights: chosen.flatMap((id) => known.get(id) ?? [])})}/>
        <section className="space-y-3">
            <h3 className={HEADING}>{t("ui_new.presence.times")}</h3>
            <div className="grid gap-3 md:grid-cols-2">
                <Span name={t("ui_new.presence.morning")} span={value.morning} onChange={(morning) => onChange({...value, morning})}/>
                <Span name={t("ui_new.presence.evening")} span={value.evening} onChange={(evening) => onChange({...value, evening})}/>
            </div>
            <div className="grid gap-3 md:grid-cols-3">
                <DurationField label={t("ui_new.presence.min_on")} seconds={value.minOn} onChange={(minOn) => onChange({...value, minOn})}/>
                <DurationField label={t("ui_new.presence.max_on")} seconds={value.maxOn} onChange={(maxOn) => onChange({...value, maxOn})}/>
                <label className={LABEL}>
                    {t("ui_new.presence.count")}
                    <Input type="number" inputMode="numeric" min={1} max={20} value={value.maxSwitchCount}
                           onChange={(event) => onChange({...value, maxSwitchCount: Math.min(20, Math.max(1, Math.round(Number(event.target.value) || 1)))})}/>
                </label>
            </div>
        </section>
    </div>;
};

const MouldEditor = ({value, onChange}: {value: MouldProtection, onChange: (value: MouldProtection) => void}) => {
    const {t} = useTranslation();
    const things = useAllThings();
    const pick = (key: keyof MouldProtection, devices: Device[]) => <label className={LABEL}>
        {t(`ui_new.mould.${key}`)}
        <select className={cn(FIELD, "text-base")} value={value[key]} onChange={(event) => onChange({...value, [key]: event.target.value})}>
            {!devices.some((device) => device.id === value[key]) && <option value={value[key]} disabled>{t("ui_new.mould.gone")}</option>}
            {devices.map((device) => <option key={device.id} value={device.id}>{[device.config.name, device.locationData?.config?.name].filter(Boolean).join(" · ")}</option>)}
        </select>
    </label>;
    return <div className="space-y-4">
        <p className="text-ink-soft">{t("ui_new.mould.explanation")}</p>
        {pick("inside", insideClimates(things))}
        {pick("outside", outsideSensors(things))}
        {pick("target", mouldTargets(things))}
        <p className="text-sm text-ink-soft">{t("ui_new.mould.target_hint")}</p>
    </div>;
};

type PlanEditorProps = {plan: Plan, roomId?: string, onChange: (plan: Plan) => void};

export const PlanEditor = ({plan, roomId, onChange}: PlanEditorProps) => {
    if (plan.kind === "windowReduction") return <WindowReductionEditor roomId={roomId} value={plan.value} onChange={(value) => onChange({...plan, value})}/>;
    if (plan.kind === "presence") return <PresenceEditor value={plan.value} onChange={(value) => onChange({...plan, value})}/>;
    return <MouldEditor value={plan.value} onChange={(value) => onChange({...plan, value})}/>;
};
