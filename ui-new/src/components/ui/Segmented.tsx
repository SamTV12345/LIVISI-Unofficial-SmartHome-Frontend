type SegmentedProps<T extends string> = {
    label: string,
    options: ReadonlyArray<{value: T, label: string}>,
    value: T,
    onChange: (value: T) => void
};

/** One choice out of a few, all of them in view. */
export const Segmented = <T extends string>({label, options, value, onChange}: SegmentedProps<T>) => (
    <div role="group" aria-label={label} className="flex flex-wrap gap-1 rounded-xl bg-line p-1">
        {options.map((option) => (
            <button
                key={option.value}
                type="button"
                aria-pressed={option.value === value}
                onClick={() => onChange(option.value)}
                className="min-h-10 rounded-lg px-3 text-sm font-semibold whitespace-nowrap aria-pressed:bg-surface"
            >
                {option.label}
            </button>
        ))}
    </div>
);
