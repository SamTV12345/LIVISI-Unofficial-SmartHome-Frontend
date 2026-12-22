import type {ComponentProps} from "react";
import * as SliderPrimitive from "@radix-ui/react-slider";
import {cn} from "@/lib/utils";

type SliderProps = ComponentProps<typeof SliderPrimitive.Root> & {
    variant?: "default" | "climate"
};

export const SliderCDN = ({className, variant = "default", "aria-label": label, ...props}: SliderProps) => (
    <SliderPrimitive.Root className={cn("relative flex h-11 w-full touch-none items-center select-none", className)} {...props}>
        <SliderPrimitive.Track className={cn("relative h-3 w-full grow overflow-hidden rounded-full bg-line-strong", variant === "climate" && "bg-linear-to-r from-chart-cold via-chart-mild to-chart-warm")}>
            <SliderPrimitive.Range className={cn("absolute h-full", variant === "default" && "bg-brand")}/>
        </SliderPrimitive.Track>
        <SliderPrimitive.Thumb aria-label={label} className="block size-7 rounded-full border-4 border-brand bg-surface focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-brand-text"/>
    </SliderPrimitive.Root>
);
