import {useState} from "react";
import {useTranslation} from "react-i18next";
import {FIELD, Input} from "@/components/ui/TextInput";
import {cn} from "@/lib/utils";

const UNITS = {s: 1, min: 60, h: 3600} as const;
type Unit = keyof typeof UNITS;

const unitFor = (seconds: number): Unit => {
    if (seconds > 0 && seconds % UNITS.h === 0) return "h";
    return seconds > 0 && seconds % UNITS.min === 0 ? "min" : "s";
};

type Props = {label: string, hint?: string, seconds: number, onChange: (seconds: number) => void};

/** A length of time, kept in seconds and entered in the unit that suits it. */
export const DurationField = ({label, hint, seconds, onChange}: Props) => {
    const {t} = useTranslation();
    const [unit, setUnit] = useState<Unit>(() => seconds === 0 ? "min" : unitFor(seconds));
    const amount = seconds / UNITS[unit];
    return <div className="flex flex-col gap-1 text-sm text-ink-soft">
        <div className="flex items-end gap-2">
            <label className="flex min-w-0 flex-1 flex-col gap-1">
                {label}
                <Input type="number" inputMode="numeric" min={0} step={1} value={Math.round(amount)}
                       onChange={(event) => onChange(Math.max(0, Math.round(Number(event.target.value) || 0)) * UNITS[unit])}/>
            </label>
            <select className={cn(FIELD, "w-auto text-base")} aria-label={t("ui_new.rule_editor.unit_of", {label})} value={unit}
                    onChange={(event) => {
                        const next = event.target.value as Unit;
                        setUnit(next);
                        onChange(Math.round(amount) * UNITS[next]);
                    }}>
                {(Object.keys(UNITS) as Unit[]).map((id) => <option key={id} value={id}>{t(`ui_new.rule_editor.unit_${id}`)}</option>)}
            </select>
        </div>
        {hint && <p>{hint}</p>}
    </div>;
};
