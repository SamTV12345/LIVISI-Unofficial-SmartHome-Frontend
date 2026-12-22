import {cn} from "@/lib/utils";

type SwitchProps = {
    label: string,
    checked: boolean,
    disabled?: boolean,
    onChange: (checked: boolean) => void,
    className?: string
};

/** The button is 44 px high for the thumb, what is seen of it is smaller. */
export const Switch = ({label, checked, disabled, onChange, className}: SwitchProps) => (
    <button
        type="button"
        role="switch"
        aria-label={label}
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn("group grid h-11 w-14 shrink-0 place-items-center rounded-full disabled:cursor-not-allowed disabled:opacity-50", className)}
    >
        <span className="flex h-8 w-14 rounded-full bg-switch-off p-1 transition-colors group-aria-checked:bg-brand">
            <span className="size-6 rounded-full bg-white transition-transform group-aria-checked:translate-x-6 group-aria-checked:bg-brand-ink"/>
        </span>
    </button>
);
