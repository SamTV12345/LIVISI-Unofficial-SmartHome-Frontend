import {Suspense, useState} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Checkbox} from "@/components/ui/CheckBox";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {queryClient} from "@/app/queryClient";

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
    const select = apiQueryClient.useMutation("put", "/exposure/{protocol}/{device}", {
        onSuccess: () => {
            setFailed(false);
            return queryClient.invalidateQueries({queryKey: listKey});
        },
        onError: () => setFailed(true)
    });
    const anySelected = data.devices.some((device) => device.selected);

    return <PageComponent title={t("ui_new.matter.page_title")} to="/settings">
        <div className="space-y-5 p-4 md:p-6">
            <p className="text-sm text-slate-600 dark:text-slate-300">{t("ui_new.matter.intro")}</p>

            {!data.active && (
                <ModernSection title={t("ui_new.matter.off_title")} description={t("ui_new.matter.off_description")}>
                    <></>
                </ModernSection>
            )}

            {data.active && (
                <ModernSection title={t("ui_new.matter.pairing_title")} description={t("ui_new.matter.pairing_description")}>
                    {data.pairing
                        ? <div className="font-mono text-2xl font-semibold tracking-wider text-gray-900 dark:text-slate-100"
                               data-testid="matter-pairing-code">{data.pairing.manualCode}</div>
                        : <p className="text-sm text-slate-500">
                            {anySelected ? t("ui_new.matter.pairing_waiting") : t("ui_new.matter.pairing_select_first")}
                        </p>}
                </ModernSection>
            )}

            <ModernSection title={t("ui_new.matter.devices_title")} description={t("ui_new.matter.devices_description")}>
                {failed && <p role="alert" className="mb-3 text-sm text-red-600">{t("ui_new.matter.change_failed")}</p>}
                {data.devices.length === 0
                    ? <p className="text-sm text-slate-500">{t("ui_new.matter.no_devices")}</p>
                    : <ul className="divide-y divide-gray-100 dark:divide-slate-800">
                        {data.devices.map((device) => (
                            <li key={device.id} className="flex items-center gap-3 py-3">
                                <Checkbox
                                    aria-label={t("ui_new.matter.toggle_label", {name: device.name})}
                                    checked={device.selected}
                                    disabled={select.isPending}
                                    onCheckedChange={(checked) => select.mutate({
                                        params: {path: {protocol: PROTOCOL, device: device.id}},
                                        body: {selected: checked === true}
                                    })}
                                />
                                <div className="min-w-0 flex-1">
                                    <div className="truncate text-sm text-gray-900 dark:text-slate-100">{device.name}</div>
                                    <div className="truncate text-xs text-slate-500">
                                        {device.room ?? t("ui_new.matter.no_room")}
                                        {!device.reachable && ` · ${t("ui_new.matter.unreachable")}`}
                                    </div>
                                </div>
                            </li>
                        ))}
                    </ul>}
            </ModernSection>
        </div>
    </PageComponent>;
};

export const MatterPage = () => (
    <Suspense fallback={<PageSkeleton cards={3}/>}>
        <MatterPageContent/>
    </Suspense>
);
