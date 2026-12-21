import {useTranslation} from "react-i18next";
import {Check} from "lucide-react";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {HomeKitDeviceList} from "@/features/settings/homekit/HomeKitDeviceList";
import {PairingCode, type Pairing} from "@/features/settings/homekit/PairingCode";
import {selectedCount, WIZARD_STEPS, type HomeKitDevice, type WizardStep} from "@/features/settings/homekit/homekitModel";

type HomeKitWizardProps = {
    step: WizardStep,
    onStep: (step: WizardStep) => void,
    onFinish: () => void,
    devices: HomeKitDevice[],
    onToggle: (device: HomeKitDevice, selected: boolean) => void,
    busy: boolean,
    pairing: Pairing | null | undefined,
    failed: boolean
};

const StepIndicator = ({current}: {current: WizardStep}) => {
    const {t} = useTranslation();
    const at = WIZARD_STEPS.indexOf(current);
    return <ol className="flex items-center gap-2" aria-label={t("ui_new.homekit.wizard_progress")}>
        {WIZARD_STEPS.map((step, index) => {
            const done = index < at;
            return <li key={step} className="flex flex-1 items-center gap-2" aria-current={index === at ? "step" : undefined}>
                <span className={"flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-semibold " + (done
                    ? "bg-emerald-600 text-white"
                    : index === at ? "bg-cyan-700 text-white" : "bg-gray-200 text-gray-600 dark:bg-slate-700 dark:text-slate-300")}>
                    {done ? <Check size={14} aria-hidden/> : index + 1}
                </span>
                <span className={"hidden text-sm sm:block " + (index === at ? "font-semibold text-gray-900 dark:text-slate-100" : "text-slate-500 dark:text-slate-400")}>
                    {t(`ui_new.homekit.step_${step}_title`)}
                </span>
                {index < WIZARD_STEPS.length - 1 && <span className="h-px flex-1 bg-gray-200 dark:bg-slate-700"/>}
            </li>;
        })}
    </ol>;
};

/** The first set-up in three steps: choose devices, pair Apple Home, done. */
export const HomeKitWizard = ({step, onStep, onFinish, devices, onToggle, busy, pairing, failed}: HomeKitWizardProps) => {
    const {t} = useTranslation();
    const chosen = selectedCount(devices);
    return <div className="space-y-4">
        <StepIndicator current={step}/>
        {failed && <p role="alert" className="text-sm text-red-600">{t("ui_new.homekit.change_failed")}</p>}

        {step === "devices" && <ModernSection title={t("ui_new.homekit.step_devices_title")} description={t("ui_new.homekit.step_devices_description")}>
            <HomeKitDeviceList devices={devices} onToggle={onToggle} busy={busy}/>
            <div className="mt-4">
                <PrimaryButton filled disabled={chosen === 0} onClick={() => onStep("pair")}>
                    {chosen === 0 ? t("ui_new.homekit.choose_one") : t("ui_new.homekit.next_with_count", {count: chosen})}
                </PrimaryButton>
            </div>
        </ModernSection>}

        {step === "pair" && <ModernSection title={t("ui_new.homekit.step_pair_title")} description={t("ui_new.homekit.step_pair_description")}>
            <PairingCode pairing={pairing} waiting={chosen > 0}/>
            <ol className="mt-4 list-decimal space-y-1 pl-5 text-sm text-gray-800 dark:text-slate-200">
                <li>{t("ui_new.homekit.apple_step_1")}</li>
                <li>{t("ui_new.homekit.apple_step_2")}</li>
                <li>{t("ui_new.homekit.apple_step_3")}</li>
                <li>{t("ui_new.homekit.apple_step_4")}</li>
            </ol>

            <div className="mt-4 grid grid-cols-2 gap-2">
                <PrimaryButton onClick={() => onStep("devices")}>{t("ui_new.homekit.back")}</PrimaryButton>
                <PrimaryButton filled disabled={!pairing} onClick={() => onStep("done")}>{t("ui_new.homekit.paired")}</PrimaryButton>
            </div>
        </ModernSection>}

        {step === "done" && <ModernSection title={t("ui_new.homekit.step_done_title")} description={t("ui_new.homekit.step_done_description")}>
            <p className="text-sm text-gray-800 dark:text-slate-200">{t("ui_new.homekit.done_body")}</p>
            <div className="mt-4">
                <PrimaryButton filled onClick={onFinish}>{t("ui_new.homekit.to_overview")}</PrimaryButton>
            </div>
        </ModernSection>}
    </div>;
};
