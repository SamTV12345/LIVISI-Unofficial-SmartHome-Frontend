import {useTranslation} from "react-i18next";
import {cn} from "@/lib/utils";

type OnOffButtonProps = {
    label: string,
    on: boolean,
    disabled?: boolean,
    onTurn: (on: boolean) => void,
    className?: string
};

/** The round button of the controller's own app: filled is on, a ring is off. */
export const OnOffButton = ({label, on, disabled, onTurn, className}: OnOffButtonProps) => {
    const {t} = useTranslation();
    return <button
        type="button"
        role="switch"
        aria-label={label}
        aria-checked={on}
        disabled={disabled}
        onClick={() => onTurn(!on)}
        className={cn("grid size-13 shrink-0 place-items-center rounded-full border-2 border-on-text text-sm font-bold tracking-wide text-on-text uppercase transition-colors aria-checked:border-on aria-checked:bg-on aria-checked:text-on-ink disabled:opacity-60", className)}
    >
        {t(on ? "ui_new.common.on" : "ui_new.common.off")}
    </button>;
};
