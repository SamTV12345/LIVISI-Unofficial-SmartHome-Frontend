type SwitchProps = {
    label: string,
    checked: boolean,
    disabled?: boolean,
    onChange: (checked: boolean) => void
};

export const Switch = ({label, checked, disabled, onChange}: SwitchProps) => (
    <button
        type="button"
        role="switch"
        aria-label={label}
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={"relative h-7 w-12 shrink-0 rounded-full transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-600 disabled:opacity-50 " + (checked ? "bg-emerald-600" : "bg-slate-400 dark:bg-slate-600")}
    >
        <span className={"absolute left-1 top-1 h-5 w-5 rounded-full bg-[#fff] shadow transition-transform " + (checked ? "translate-x-5" : "")}/>
    </button>
);
