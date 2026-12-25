import {type ReactNode, useState} from "react";
import {Loader2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {showFailure} from "@/lib/api/failure";

export const PageCard = ({title, children}: {title?: string, children: ReactNode}) =>
    <section className="space-y-4 rounded-2xl bg-surface p-5 md:p-6">
        {title && <h2 className="text-lg font-semibold tracking-tight">{title}</h2>}
        {children}
    </section>;

export const Working = ({children}: {children?: ReactNode}) => {
    const {t} = useTranslation();
    return <PageCard>
        <div className="flex items-center gap-3" role="status">
            <Loader2 className="animate-spin" size={20} aria-hidden/>{children ?? t("ui_new.plugin_page.working")}
        </div>
    </PageCard>;
};

export const NextButton = ({disabled, onClick}: {disabled?: boolean, onClick?: () => void}) => {
    const {t} = useTranslation();
    return <PrimaryButton filled type={onClick ? "button" : "submit"} disabled={disabled} onClick={onClick}>{t("ui_new.device_wizard.next")}</PrimaryButton>;
};

/**
 * Runs something on the controller and remembers whether it is under way or was refused. A toast says so and why;
 * with `ownText` the page itself says what to correct when the answer is no.
 */
export const useTask = ({ownText = false}: {ownText?: boolean} = {}) => {
    const {t} = useTranslation();
    const [state, setState] = useState<"idle" | "working" | "failed">("idle");
    const run = async (task: () => Promise<boolean | void>) => {
        setState("working");
        try {
            const accepted = await task();
            setState(accepted === false ? "failed" : "idle");
            if (accepted === false && !ownText) showFailure(t("ui_new.plugin_page.refused"), undefined);
        } catch (error) {
            setState("failed");
            showFailure(t("ui_new.plugin_page.refused"), error);
        }
    };
    return {working: state === "working", failed: state === "failed", run, forget: () => setState("idle")};
};

/** A setting that could not be stored must not keep the device from being finished. */
export const GoOnWithout = ({onNext}: {onNext: () => void}) => {
    const {t} = useTranslation();
    return <PrimaryButton onClick={() => onNext()}>{t("ui_new.plugin_page.go_on_without")}</PrimaryButton>;
};
