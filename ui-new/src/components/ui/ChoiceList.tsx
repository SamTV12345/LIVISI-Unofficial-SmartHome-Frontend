import type {ReactNode} from "react";
import {ChevronDown, ChevronRight, type LucideIcon} from "lucide-react";

/** Rows to pick one from; a tap on a row is the choice. */
export const ChoiceList = ({children}: {children: ReactNode}) =>
    <ul className="divide-y divide-line overflow-hidden rounded-xl border border-line bg-surface">{children}</ul>;

type ChoiceProps = {label: string, detail?: string, icon?: LucideIcon, onSelect: () => void};

export const Choice = ({label, detail, icon: Icon, onSelect}: ChoiceProps) => <li>
    <button type="button" onClick={onSelect} className="flex min-h-12 w-full items-center justify-between gap-3 px-4 py-3 text-left hover:bg-surface-soft">
        {Icon && <Icon size={22} strokeWidth={1.8} className="shrink-0 text-ink-soft" aria-hidden/>}
        <span className="min-w-0 flex-1">
            <span className="block font-medium text-ink">{label}</span>
            {detail && <span className="block text-sm text-ink-soft">{detail}</span>}
        </span>
        <ChevronRight size={16} className="shrink-0" aria-hidden/>
    </button>
</li>;

type ChoiceGroupProps = {label: string, open: boolean, onToggle: () => void, children: ReactNode};

export const ChoiceGroup = ({label, open, onToggle, children}: ChoiceGroupProps) => <li>
    <button type="button" aria-expanded={open} onClick={onToggle} className="flex min-h-12 w-full items-center justify-between gap-3 px-4 py-3 text-left font-semibold text-ink">
        {label}
        {open ? <ChevronDown size={16} aria-hidden/> : <ChevronRight size={16} aria-hidden/>}
    </button>
    {open && <ul className="divide-y divide-line border-t border-line bg-surface-soft pl-3">{children}</ul>}
</li>;
