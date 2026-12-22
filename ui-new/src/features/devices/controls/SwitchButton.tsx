import {Power} from "lucide-react";
import {useTranslation} from "react-i18next";
import {cn} from "@/lib/utils";

type SwitchButtonProps = {
    on: boolean,
    pending?: boolean,
    onTurn: (on: boolean) => void
};

/** The large switch of the details: says what is, and what a tap does. */
export const SwitchButton = ({on, pending, onTurn}: SwitchButtonProps) => {
    const {t} = useTranslation();
    return <button
        type="button"
        disabled={pending}
        aria-pressed={on}
        onClick={() => onTurn(!on)}
        className={cn("flex min-h-15 w-full items-center justify-center gap-3 rounded-xl text-lg font-semibold", on ? "bg-brand text-brand-ink" : "bg-surface-soft text-ink")}
    >
        <Power size={20} aria-hidden/>{t(on ? "ui_new.switching.turn_off" : "ui_new.switching.turn_on")}
    </button>;
};
