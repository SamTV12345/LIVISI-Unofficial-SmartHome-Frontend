import type {ReactNode} from "react";
import {SliderCDN} from "@/components/ui/Slider";

type LevelSliderProps = {
    label: string,
    /** The value as a person reads it, e.g. `80 %`. */
    shown: string,
    min: number,
    max: number,
    step?: number,
    value: number,
    onChange: (value: number) => void,
    above?: ReactNode
};

/** A slider with its name and its value over it. */
export const LevelSlider = ({label, shown, min, max, step = 1, value, onChange, above}: LevelSliderProps) => (
    <div>
        <div className="flex items-baseline justify-between gap-3">
            <span className="text-ink-soft">{label}</span>
            <span className="text-lg font-semibold tabular-nums">{shown}</span>
        </div>
        {above}
        <SliderCDN aria-label={label} min={min} max={max} step={step} value={[value]} onValueChange={([next]) => onChange(next)}/>
    </div>
);
