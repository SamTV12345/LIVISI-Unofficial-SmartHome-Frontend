import type {ReactNode} from "react";
import {useNavigate} from "react-router-dom";
import {Check, ChevronRight} from "lucide-react";
import {cn} from "@/lib/utils";

export type PageBoxProps = {
    children?: ReactNode,
    title?: string,
    description?: ReactNode,
    to?: string,
    variant?: "default" | "gray",
    onClick?: () => void,
    selected?: boolean,
    className?: string
};

export const PageBox = ({description, title, className, selected, onClick, children, to, variant}: PageBoxProps) => {
    const navigate = useNavigate();
    const isClickable = Boolean(to || onClick);

    return <div
        className={cn(
            "relative rounded-2xl bg-surface p-5",
            variant === "gray" && "bg-transparent px-1 pt-3 pb-0",
            isClickable && "cursor-pointer outline-line-strong hover:outline-2",
            className
        )}
        onClick={() => {
            if (to) navigate(to);
            onClick?.();
        }}
    >
        {title && <h2 className="pr-8 text-lg font-semibold">{title}</h2>}
        {description && <div className="mt-1 text-sm text-ink-soft">{description}</div>}
        {to && <ChevronRight className="absolute right-4 top-5 text-ink-soft" aria-hidden/>}
        {selected && <Check className="absolute right-4 top-5 text-brand-text" aria-hidden/>}
        {children && <div className={title ? "mt-3" : undefined}>{children}</div>}
    </div>;
};
