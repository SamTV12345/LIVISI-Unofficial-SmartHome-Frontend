import {Check} from "lucide-react";
import {useId} from "react";

type ModeChoiceProps<T extends string> = {
    title: string,
    modes: ReadonlyArray<{value: T, label: string, hint?: string}>,
    value: unknown,
    disabled?: boolean,
    onChoose: (value: T) => void
};

/** One mode out of a few, one below the other with what it means. */
export const ModeChoice = <T extends string>({title, modes, value, disabled, onChoose}: ModeChoiceProps<T>) => {
    const name = useId();
    return <fieldset disabled={disabled}>
        <legend className="mb-1 font-semibold">{title}</legend>
        <div className="divide-y border-y">
            {modes.map((mode) => (
                <label key={mode.value} className="flex min-h-13 cursor-pointer items-center justify-between gap-3 py-2 has-focus-visible:outline-2 has-focus-visible:outline-brand-text">
                    <span>
                        <span className="block font-medium">{mode.label}</span>
                        {mode.hint && <span className="block text-sm text-ink-soft">{mode.hint}</span>}
                    </span>
                    <input type="radio" name={name} className="sr-only" checked={mode.value === value} onChange={() => onChoose(mode.value)}/>
                    {mode.value === value && <Check size={22} aria-hidden className="shrink-0 text-on-text"/>}
                </label>
            ))}
        </div>
    </fieldset>;
};
