import {Suspense, useState} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {ExposureSwitch} from "@/features/settings/ExposureSwitch";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";
import {HomeKitDeviceList} from "@/features/settings/homekit/HomeKitDeviceList";
import {HomeKitWizard} from "@/features/settings/homekit/HomeKitWizard";
import {selectedCount, startsWithSetup, type HomeKitDevice, type WizardStep} from "@/features/settings/homekit/homekitModel";

const PROTOCOL = "homekit";
// While the gateway has not made a setup code yet, the page looks again until it has.
const PAIRING_POLL_MS = 3000;

const HomeKitPageContent = () => {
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
    const toggle = (device: HomeKitDevice, selected: boolean) => select.mutate({
        params: {path: {protocol: PROTOCOL, device: device.id}},
        body: {selected}
    });
    const count = selectedCount(data.devices);

    return <PageComponent title={t("ui_new.homekit.page_title")} to="/settings" subtitle={t("ui_new.homekit.hero_subtitle")}>
        <div className="space-y-5">
            <ExposureSwitch
                protocol={PROTOCOL}
                name="HomeKit"
                active={data.active}
                onSwitched={(active) => setWizard(active && startsWithSetup(data.devices) ? "devices" : null)}
            />

            {data.active && wizard && (
                <HomeKitWizard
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
                <p className="rounded-xl bg-surface-soft text-ink-soft">
                    {t("ui_new.homekit.overview_hint")}
                </p>
                <ModernSection title={t("ui_new.homekit.overview_title")} actionSlot={<span className="text-ink-soft">{t("ui_new.homekit.badge_count", {count})}</span>} description={t("ui_new.homekit.overview_description")}>
                    {failed && <p role="alert" className="mb-3 text-sm text-alarm-text">{t("ui_new.homekit.change_failed")}</p>}
                    <HomeKitDeviceList devices={data.devices} onToggle={toggle} busy={select.isPending}/>
                </ModernSection>
                <ModernSection title={t("ui_new.homekit.pairing_section_title")} description={t("ui_new.homekit.pairing_section_description")}>
                    <PrimaryButton onClick={() => setWizard("pair")}>{t("ui_new.homekit.show_setup")}</PrimaryButton>
                </ModernSection>
            </>}
        </div>
    </PageComponent>;
};

export const HomeKitPage = () => (
    <Suspense fallback={<PageSkeleton cards={3}/>}>
        <HomeKitPageContent/>
    </Suspense>
);
