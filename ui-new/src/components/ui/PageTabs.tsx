type PageTabsProps<T extends string> = {
    label: string,
    options: ReadonlyArray<{value: T, label: string}>,
    value: T,
    onChange: (value: T) => void
};

/** Two or three ways to look at the same list, over its whole width. */
export const PageTabs = <T extends string>({label, options, value, onChange}: PageTabsProps<T>) => (
    <div role="group" aria-label={label} className="flex">
        {options.map((option) => (
            <button
                key={option.value}
                type="button"
                aria-pressed={option.value === value}
                onClick={() => onChange(option.value)}
                className="min-h-12 flex-1 border-b-3 border-line-strong font-semibold text-ink-soft aria-pressed:border-on aria-pressed:text-on-text"
            >
                {option.label}
            </button>
        ))}
    </div>
);
