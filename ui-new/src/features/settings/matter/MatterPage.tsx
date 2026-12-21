import {Suspense, useState} from "react";
import {useTranslation} from "react-i18next";
import {Blocks, CheckCircle2, PowerOff} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {ExposureSwitch} from "@/features/settings/ExposureSwitch";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {MatterDeviceList} from "@/features/settings/matter/MatterDeviceList";
import {MatterWizard} from "@/features/settings/matter/MatterWizard";
import {selectedCount, startsWithSetup, type MatterDevice, type WizardStep} from "@/features/settings/matter/matterModel";

const PROTOCOL = "matter";
// While the gateway has not made a code yet, the page looks again until it has.
const PAIRING_POLL_MS = 3000;

const MatterPageContent = () => {
    const {t} = useTranslation();
    const [failed, setFailed] = useState(false);
    const listOptions = {params: {path: {protocol: PROTOCOL}}};
    const listKey = apiQueryClient.queryOptions("get", "/exposure/{protocol}", listOptions).queryKey;
    const {data} = apiQueryClient.useSuspenseQuery("get", "/exposure/{protocol}", listOptions, {
        refetchInterval: (query) => {
            const list = query.state.data;
            const waiting = list?.active && !list.pairing && list.devices.some((device) => device.selected);
            return waiting ? PAIRING_POLL_MS : false;
        }
    });
    // The set-up opens once, when nothing is offered yet; it stays open until it is finished.
    const [wizard, setWizard] = useState<WizardStep | null>(() => data.active && startsWithSetup(data.devices) ? "devices" : null);
    const select = apiQueryClient.useMutation("put", "/exposure/{protocol}/{device}", {
        onSuccess: () => {
            setFailed(false);
            return queryClient.invalidateQueries({queryKey: listKey});
        },
        onError: () => setFailed(true)
    });
    const toggle = (device: MatterDevice, selected: boolean) => select.mutate({
        params: {path: {protocol: PROTOCOL, device: device.id}},
        body: {selected}
    });
    const count = selectedCount(data.devices);

    return <PageComponent title={t("ui_new.matter.page_title")} to="/settings">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.matter.page_title")}
                subtitle={t("ui_new.matter.hero_subtitle")}
                badges={[
                    {label: data.active ? t("ui_new.matter.badge_active") : t("ui_new.matter.badge_off"), icon: data.active ? <CheckCircle2 size={14}/> : <PowerOff size={14}/>},
                    ...(data.active ? [{label: t("ui_new.matter.badge_count", {count}), icon: <Blocks size={14}/>}] : [])
                ]}
            />

            <ExposureSwitch
                protocol={PROTOCOL}
                name="Matter"
                active={data.active}
                onSwitched={(active) => setWizard(active && startsWithSetup(data.devices) ? "devices" : null)}
            />

            {data.active && wizard && (
                <MatterWizard
                    step={wizard}
                    onStep={setWizard}
                    onFinish={() => setWizard(null)}
                    devices={data.devices}
                    onToggle={toggle}
                    busy={select.isPending}
                    pairing={data.pairing}
                    failed={failed}
                />
            )}

            {data.active && !wizard && <>
                <p className="rounded-xl border border-cyan-100 bg-cyan-50/60 p-4 text-sm text-gray-800 dark:border-cyan-900 dark:bg-slate-900 dark:text-slate-200">
                    {t("ui_new.matter.overview_hint")}
                </p>
                <ModernSection title={t("ui_new.matter.overview_title")} description={t("ui_new.matter.overview_description")}>
                    {failed && <p role="alert" className="mb-3 text-sm text-red-600">{t("ui_new.matter.change_failed")}</p>}
                    <MatterDeviceList devices={data.devices} onToggle={toggle} busy={select.isPending}/>
                </ModernSection>
                <ModernSection title={t("ui_new.matter.pairing_section_title")} description={t("ui_new.matter.pairing_section_description")}>
                    <PrimaryButton onClick={() => setWizard("pair")}>{t("ui_new.matter.show_setup")}</PrimaryButton>
                </ModernSection>
            </>}
        </div>
    </PageComponent>;
};

export const MatterPage = () => (
    <Suspense fallback={<PageSkeleton cards={3}/>}>
        <MatterPageContent/>
    </Suspense>
);
