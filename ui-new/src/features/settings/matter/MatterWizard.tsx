import {useState} from "react";
import {useTranslation} from "react-i18next";
import {Check} from "lucide-react";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {MatterDeviceList} from "@/features/settings/matter/MatterDeviceList";
import {PairingCode, type Pairing} from "@/features/settings/matter/PairingCode";
import {selectedCount, WIZARD_STEPS, type MatterDevice, type WizardStep} from "@/features/settings/matter/matterModel";

type MatterWizardProps = {
    step: WizardStep,
    onStep: (step: WizardStep) => void,
    onFinish: () => void,
    devices: MatterDevice[],
    onToggle: (device: MatterDevice, selected: boolean) => void,
    busy: boolean,
    pairing: Pairing | null | undefined,
    failed: boolean
};

const StepIndicator = ({current}: {current: WizardStep}) => {
    const {t} = useTranslation();
    const at = WIZARD_STEPS.indexOf(current);
    return <ol className="flex items-center gap-2" aria-label={t("ui_new.matter.wizard_progress")}>
        {WIZARD_STEPS.map((step, index) => {
            const done = index < at;
            return <li key={step} className="flex flex-1 items-center gap-2" aria-current={index === at ? "step" : undefined}>
                <span className={"flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-semibold " + (done
                    ? "bg-emerald-600 text-white"
                    : index === at ? "bg-cyan-700 text-white" : "bg-gray-200 text-gray-600 dark:bg-slate-700 dark:text-slate-300")}>
                    {done ? <Check size={14} aria-hidden/> : index + 1}
                </span>
                <span className={"hidden text-sm sm:block " + (index === at ? "font-semibold text-gray-900 dark:text-slate-100" : "text-slate-500 dark:text-slate-400")}>
                    {t(`ui_new.matter.step_${step}_title`)}
                </span>
                {index < WIZARD_STEPS.length - 1 && <span className="h-px flex-1 bg-gray-200 dark:bg-slate-700"/>}
            </li>;
        })}
    </ol>;
};

/** The first set-up in three steps: choose devices, pair the voice assistant, done. */
export const MatterWizard = ({step, onStep, onFinish, devices, onToggle, busy, pairing, failed}: MatterWizardProps) => {
    const {t} = useTranslation();
    const chosen = selectedCount(devices);
    const [reopenResult, setReopenResult] = useState<"ok" | "failed" | null>(null);
    const reopen = apiQueryClient.useMutation("post", "/exposure/matter/pairing-window", {
        onSuccess: () => setReopenResult("ok"),
        onError: () => setReopenResult("failed")
    });
    return <div className="space-y-4">
        <StepIndicator current={step}/>
        {failed && <p role="alert" className="text-sm text-red-600">{t("ui_new.matter.change_failed")}</p>}

        {step === "devices" && <ModernSection title={t("ui_new.matter.step_devices_title")} description={t("ui_new.matter.step_devices_description")}>
            <MatterDeviceList devices={devices} onToggle={onToggle} busy={busy}/>
            <div className="mt-4">
                <PrimaryButton filled disabled={chosen === 0} onClick={() => onStep("pair")}>
                    {chosen === 0 ? t("ui_new.matter.choose_one") : t("ui_new.matter.next_with_count", {count: chosen})}
                </PrimaryButton>
            </div>
        </ModernSection>}

        {step === "pair" && <ModernSection title={t("ui_new.matter.step_pair_title")} description={t("ui_new.matter.step_pair_description")}>
            <PairingCode pairing={pairing} waiting={chosen > 0}/>
            <ol className="mt-4 list-decimal space-y-1 pl-5 text-sm text-gray-800 dark:text-slate-200">
                <li>{t("ui_new.matter.alexa_step_1")}</li>
                <li>{t("ui_new.matter.alexa_step_2")}</li>
                <li>{t("ui_new.matter.alexa_step_3")}</li>
                <li>{t("ui_new.matter.alexa_step_4")}</li>
            </ol>
            <p className="mt-3 text-xs text-slate-500 dark:text-slate-400">{t("ui_new.matter.other_assistants")}</p>

            <div className="mt-4 rounded-lg border border-gray-200 p-3 dark:border-slate-700">
                <p className="text-xs text-slate-500 dark:text-slate-400">{t("ui_new.matter.reopen_window_hint")}</p>
                <div className="mt-2">
                    <PrimaryButton disabled={!pairing || reopen.isPending} onClick={() => {
                        setReopenResult(null);
                        reopen.mutate({});
                    }}>
                        {t("ui_new.matter.reopen_window_button")}
                    </PrimaryButton>
                </div>
                {reopenResult === "ok" && <p className="mt-2 text-sm text-emerald-700 dark:text-emerald-400">{t("ui_new.matter.reopen_window_success")}</p>}
                {reopenResult === "failed" && <p role="alert" className="mt-2 text-sm text-red-600">{t("ui_new.matter.reopen_window_failed")}</p>}
            </div>

            <div className="mt-4 grid grid-cols-2 gap-2">
                <PrimaryButton onClick={() => onStep("devices")}>{t("ui_new.matter.back")}</PrimaryButton>
                <PrimaryButton filled disabled={!pairing} onClick={() => onStep("done")}>{t("ui_new.matter.paired")}</PrimaryButton>
            </div>
        </ModernSection>}

        {step === "done" && <ModernSection title={t("ui_new.matter.step_done_title")} description={t("ui_new.matter.step_done_description")}>
            <p className="text-sm text-gray-800 dark:text-slate-200">{t("ui_new.matter.done_body")}</p>
            <div className="mt-4">
                <PrimaryButton filled onClick={onFinish}>{t("ui_new.matter.to_overview")}</PrimaryButton>
            </div>
        </ModernSection>}
    </div>;
};
