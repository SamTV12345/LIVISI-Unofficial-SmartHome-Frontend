import type {ComponentProps} from "react";
import {cn} from "@/lib/utils";

export const FIELD = "min-h-12 w-full rounded-xl border border-line-strong bg-surface px-4 text-ink placeholder:text-ink-soft";

/** `ref` is an ordinary prop since React 19. */
export const Input = ({className, type = "text", ...props}: ComponentProps<"input">) =>
    <input type={type} className={cn(FIELD, className)} {...props}/>;
