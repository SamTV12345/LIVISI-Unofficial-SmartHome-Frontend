import type {ReactNode} from "react";
import {cn} from "@/lib/utils";

type ModernSectionProps = {
    title: string,
    description?: ReactNode,
    icon?: ReactNode,
    actionSlot?: ReactNode,
    children: ReactNode,
    className?: string
};

/** A part of a page with a heading of its own. */
export const ModernSection = ({title, description, icon, actionSlot, children, className}: ModernSectionProps) => (
    <section className={cn("rounded-2xl bg-surface p-5 md:p-6", className)}>
        <div className="mb-4 flex flex-wrap items-center gap-x-3 gap-y-1">
            {icon}
            <h2 className="text-lg font-semibold tracking-tight">{title}</h2>
            {actionSlot && <div className="ml-auto">{actionSlot}</div>}
            {description && <p className="basis-full text-sm text-ink-soft">{description}</p>}
        </div>
        {children}
    </section>
);
