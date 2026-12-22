import type {ReactNode} from "react";
import {Minus, Plus} from "lucide-react";
import {cn} from "@/lib/utils";

type StepperProps = {
    /** What the value is, already written for a person, e.g. `Soll 21,5°`. */
    children: ReactNode,
    value: number,
    min: number,
    max: number,
    step: number,
    onChange: (value: number) => void,
    labels: {less: string, more: string},
    className?: string
};

const BUTTON = "grid size-11 shrink-0 place-items-center rounded-lg bg-surface text-ink disabled:opacity-40";

/** Minus and plus around a value. */
export const Stepper = ({children, value, min, max, step, onChange, labels, className}: StepperProps) => (
    <div className={cn("flex items-center justify-between gap-1 rounded-xl bg-ink/7 p-1", className)}>
        <button type="button" aria-label={labels.less} disabled={value <= min} className={BUTTON} onClick={() => onChange(Math.max(min, value - step))}>
            <Minus size={18} aria-hidden/>
        </button>
        <output className="min-w-20 text-center font-semibold tabular-nums">{children}</output>
        <button type="button" aria-label={labels.more} disabled={value >= max} className={BUTTON} onClick={() => onChange(Math.min(max, value + step))}>
            <Plus size={18} aria-hidden/>
        </button>
    </div>
);
