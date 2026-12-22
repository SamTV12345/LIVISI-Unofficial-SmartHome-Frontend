import type {ComponentProps} from "react";
import {cn} from "@/lib/utils";

type PrimaryButtonProps = ComponentProps<"button"> & {
    filled?: boolean,
    /** `success` is the normal case; `error` is for what cannot be undone. */
    status?: "success" | "error" | "warning"
};

const FILLED = {
    success: "border-brand bg-brand text-brand-ink",
    error: "border-alarm-text bg-alarm-text text-surface",
    warning: "border-line-strong bg-surface-soft text-ink"
};
const OUTLINE = {
    success: "border-line-strong bg-surface text-ink",
    error: "border-line-strong bg-surface text-alarm-text",
    warning: "border-line-strong bg-surface text-ink"
};

export const PrimaryButton = ({className, status = "success", filled = false, type = "button", ...props}: PrimaryButtonProps) => (
    <button
        type={type}
        className={cn(
            "inline-flex min-h-12 w-full items-center justify-center gap-2 rounded-xl border px-5 py-2 font-semibold transition-colors enabled:hover:border-brand-text disabled:cursor-not-allowed disabled:opacity-50",
            (filled ? FILLED : OUTLINE)[status],
            className
        )}
        {...props}
    />
);
