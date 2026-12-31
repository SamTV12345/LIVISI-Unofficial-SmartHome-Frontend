import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {FIELD, Input} from "@/components/ui/TextInput";
import {TRIGGERS, webhookAddress, WEATHER_UNITS, type Trigger} from "@/features/automation/gatewayRules/gatewayRules";
import {toast} from "@/lib/useToast";

const LABEL = "flex flex-col gap-1 text-sm text-ink-soft";
const KINDS = Object.keys(TRIGGERS) as Trigger["kind"][];
type WeatherValue = keyof typeof WEATHER_UNITS;

type Props = {trigger: Trigger, hasCalendar: boolean, onChange: (trigger: Trigger) => void};

const Hint = ({text}: {text: string}) => <p className="text-sm text-ink-soft">{text}</p>;

const Details = ({trigger, hasCalendar, onChange}: Props) => {
    const {t} = useTranslation();
    switch (trigger.kind) {
        case "weather": return <div className="grid gap-3 sm:grid-cols-3">
            <label className={LABEL}>
                {t("ui_new.gateway_rules.kind_weather")}
                <select className={FIELD} value={trigger.value} onChange={({target}) => onChange({...trigger, value: target.value as WeatherValue})}>
                    {(Object.keys(WEATHER_UNITS) as WeatherValue[]).map((value) => <option key={value} value={value}>{t(`ui_new.gateway_rules.weather_${value}`)}</option>)}
                </select>
            </label>
            <label className={LABEL}>
                {t("ui_new.gateway_rules.compare")}
                <select className={FIELD} value={trigger.above ? "above" : "below"} onChange={({target}) => onChange({...trigger, above: target.value === "above"})}>
                    {(["above", "below"] as const).map((value) => <option key={value} value={value}>{t(`ui_new.gateway_rules.${value}`)}</option>)}
                </select>
            </label>
            <label className={LABEL}>
                {t("ui_new.gateway_rules.limit", {unit: WEATHER_UNITS[trigger.value], interpolation: {escapeValue: false}})}
                <Input type="number" required step="any" defaultValue={trigger.limit} onChange={({target}) => onChange({...trigger, limit: target.valueAsNumber})}/>
            </label>
        </div>;
        case "price_below": return <>
            <label className={LABEL}>
                {t("ui_new.gateway_rules.cents")}
                <Input type="number" required step="any" defaultValue={trigger.cents} onChange={({target}) => onChange({...trigger, cents: target.valueAsNumber})}/>
            </label>
            <Hint text={t("ui_new.gateway_rules.cents_hint")}/>
        </>;
        case "cheapest_hours": return <>
            <label className={LABEL}>
                {t("ui_new.gateway_rules.hours")}
                <Input type="number" required min={1} max={23} defaultValue={trigger.hours} onChange={({target}) => onChange({...trigger, hours: target.valueAsNumber})}/>
            </label>
            <Hint text={t("ui_new.gateway_rules.hours_hint")}/>
        </>;
        case "calendar": return <>
            <label className={LABEL}>
                {t("ui_new.gateway_rules.calendar_text")}
                <Input required value={trigger.text} onChange={({target}) => onChange({...trigger, text: target.value})}/>
            </label>
            <Hint text={t(hasCalendar ? "ui_new.gateway_rules.calendar_hint" : "ui_new.gateway_rules.calendar_missing")}/>
        </>;
        case "webhook": {
            if (!trigger.secret) return <Hint text={t("ui_new.gateway_rules.webhook_hint")}/>;
            const address = webhookAddress(trigger.secret);
            const copy = () => navigator.clipboard.writeText(address).then(() => toast({title: t("ui_new.gateway_rules.copied")}));
            return <div className="flex flex-col gap-2 sm:flex-row sm:items-end">
                <label className={`${LABEL} flex-1`}>
                    {t("ui_new.gateway_rules.webhook_url")}
                    <Input readOnly value={address} onFocus={({target}) => target.select()}/>
                </label>
                {/* Only a page that came over https may write to the clipboard. */}
                {window.isSecureContext && <PrimaryButton className="sm:w-auto" onClick={() => void copy()}>{t("ui_new.gateway_rules.copy")}</PrimaryButton>}
            </div>;
        }
    }
};

export const TriggerFields = (props: Props) => {
    const {t} = useTranslation();
    const {trigger, onChange} = props;
    return <fieldset className="space-y-3">
        <legend className="mb-1 font-semibold">{t("ui_new.gateway_rules.when")}</legend>
        <select className={FIELD} aria-label={t("ui_new.gateway_rules.when")} value={trigger.kind} onChange={({target}) => onChange(TRIGGERS[target.value as Trigger["kind"]])}>
            {KINDS.map((kind) => <option key={kind} value={kind}>{t(`ui_new.gateway_rules.kind_${kind}`)}</option>)}
        </select>
        <Details key={trigger.kind} {...props}/>
    </fieldset>;
};
