import type {ReactNode} from "react";
import {Link} from "react-router-dom";
import {ChevronLeft} from "lucide-react";
import {useTranslation} from "react-i18next";

type PageComponentProps = {
    children: ReactNode,
    title: string,
    /** One line under the title. */
    subtitle?: ReactNode,
    /** Where the way back leads; pages of the main menu have none. */
    to?: string,
    /** A way back that is no page of its own, e.g. the previous step of a wizard. */
    onBack?: () => void,
    actionButton?: ReactNode
};

/** The frame of every page: way back, title, action, content. React puts the `<title>` into the head. */
export const PageComponent = ({children, title, subtitle, to, onBack, actionButton}: PageComponentProps) => {
    const {t} = useTranslation();
    return <div className="flex flex-col gap-6 pt-2 md:pt-5">
        <title>{`${title} – SmartHome`}</title>
        <header className="flex flex-col gap-3">
            {to && <Link to={to} className="inline-flex min-h-11 items-center gap-1 self-start font-semibold text-brand-text">
                <ChevronLeft size={18} aria-hidden/>{t("ui_new.common.back")}
            </Link>}
            {onBack && <button type="button" onClick={onBack} className="inline-flex min-h-11 items-center gap-1 self-start font-semibold text-brand-text">
                <ChevronLeft size={18} aria-hidden/>{t("ui_new.common.back")}
            </button>}
            <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
                <div className="min-w-0 max-w-3xl flex-1 basis-72">
                    <h1 className="text-3xl font-semibold tracking-tight text-balance md:text-4xl">{title}</h1>
                    {subtitle && <p className="mt-2 text-ink-soft">{subtitle}</p>}
                </div>
                {actionButton}
            </div>
        </header>
        {children}
    </div>;
};
