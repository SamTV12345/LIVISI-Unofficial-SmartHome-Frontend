import {ChangeEvent, Suspense, useRef} from "react";
import {useMutation, useQueryClient} from "@tanstack/react-query";
import {useTranslation} from "react-i18next";
import {Download, Upload} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {showFailure} from "@/lib/api/failure";
import {ApiError, apiQueryClient, openapiFetchClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";

type StoredKey = components["schemas"]["DeviceKeyDoc"];
type PairedDevice = components["schemas"]["PairedDeviceDoc"];

/** A rejected list says in its body which line is wrong. */
const rejectionOf = (error: unknown): string | undefined =>
    error instanceof ApiError && error.status === 400 && error.responseText ? error.responseText : undefined;

const Row = ({name, details, faded = false}: {name: string, details: string[], faded?: boolean}) => (
    <li className="py-2">
        <div className={faded ? "text-ink-soft" : "font-medium text-ink"}>{name}</div>
        <div className="flex flex-wrap gap-x-3 font-mono text-xs text-ink-soft">
            {details.map((detail) => <span key={detail} className="break-all">{detail}</span>)}
        </div>
    </li>
);

const nameOf = ({name, room}: PairedDevice) => room ? `${name} · ${room}` : name;

/** The paired devices without a key: they could not be brought back without the controller. */
const MissingKeys = ({missing}: {missing: PairedDevice[]}) => {
    const {t} = useTranslation();
    if (missing.length === 0) {
        return <p className="text-sm text-ok-ink">{t("ui_new.device_keys.none_missing")}</p>;
    }
    return <ModernSection title={t("ui_new.device_keys.missing_title", {count: missing.length})}
                          description={t("ui_new.device_keys.missing_description")}>
        <ul className="divide-y divide-line text-sm">
            {missing.map((device) => <Row key={device.id} name={nameOf(device)} details={[device.serialNo]}/>)}
        </ul>
    </ModernSection>;
};

const StoredKeys = ({keys, homeKnown}: {keys: StoredKey[], homeKnown: boolean}) => {
    const {t} = useTranslation();
    return <ul className="divide-y divide-line text-sm">
        {keys.map(({serialNo, sgtin, device}) => device
            ? <Row key={serialNo} name={nameOf(device)} details={[serialNo, sgtin]}/>
            // As long as the devices are not known, that none was found says nothing.
            : <Row key={serialNo} faded name={homeKnown ? t("ui_new.device_keys.not_paired") : serialNo}
                   details={homeKnown ? [serialNo, sgtin] : [sgtin]}/>)}
    </ul>;
};

const DeviceKeysContent = () => {
    const {t} = useTranslation();
    const queryClient = useQueryClient();
    const fileInput = useRef<HTMLInputElement>(null);
    const {data, error} = apiQueryClient.useQuery("get", "/device-keys", undefined, {retry: false});

    const upload = useMutation({
        mutationFn: async (list: string) => {
            const {data: stored} = await openapiFetchClient.PUT("/device-keys", {
                body: list,
                bodySerializer: (body) => body as string,
                headers: {"Content-Type": "text/csv"}
            });
            return stored;
        },
        meta: {failed: false},
        onError: (error) => {
            if (!rejectionOf(error)) showFailure(t("ui_new.device_keys.upload_failed"), error);
        },
        onSuccess: () => queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/device-keys").queryKey})
    });

    const download = useMutation({
        mutationFn: async () => {
            const {data: file} = await openapiFetchClient.GET("/device-keys/export", {parseAs: "blob"});
            if (!file) {
                return;
            }
            const link = document.createElement("a");
            link.href = URL.createObjectURL(file);
            link.download = "device-keys.csv";
            link.click();
            URL.revokeObjectURL(link.href);
        },
        meta: {failed: t("ui_new.device_keys.download_failed")}
    });

    const chosen = async (event: ChangeEvent<HTMLInputElement>) => {
        const file = event.target.files?.[0];
        event.target.value = "";
        if (file) {
            upload.mutate(await file.text());
        }
    };

    const devices = data?.devices ?? [];
    const rejection = rejectionOf(upload.error);

    return <PageComponent title={t("ui_new.device_keys.page_title")} to="/settings" subtitle={t("ui_new.device_keys.hero_subtitle")}>
        <div className="space-y-5">
            {!data && !error && <PageSkeleton cards={1}/>}
            {error && <p role="alert" className="text-sm text-alarm-text">{t("ui_new.device_keys.load_failed")}</p>}
            {data && <ModernSection title={t("ui_new.device_keys.upload_title")} description={t("ui_new.device_keys.upload_description")}>
                <input ref={fileInput} type="file" accept=".csv,text/csv,text/plain" className="hidden"
                       aria-label={t("ui_new.device_keys.file_label")} onChange={chosen}/>
                <div className="flex flex-wrap gap-3">
                    <PrimaryButton filled disabled={upload.isPending} onClick={() => fileInput.current?.click()}>
                        <Upload size={14} className="mr-2 inline" aria-hidden/>{t("ui_new.device_keys.upload")}
                    </PrimaryButton>
                    <PrimaryButton disabled={download.isPending || devices.length === 0} onClick={() => download.mutate()}>
                        <Download size={14} className="mr-2 inline" aria-hidden/>{t("ui_new.device_keys.download")}
                    </PrimaryButton>
                </div>
                {upload.isSuccess && <p role="status" className="mt-3 text-sm text-ok-ink">
                    {t("ui_new.device_keys.stored", {count: upload.data?.stored ?? 0})}
                </p>}
                {rejection && <p role="alert" className="mt-3 text-sm text-alarm-text">{t("ui_new.device_keys.rejected", {reason: rejection})}</p>}
            </ModernSection>}
            {data?.homeKnown === false && <p role="status" className="text-sm text-ink-soft">{t("ui_new.device_keys.home_unknown")}</p>}
            {data?.homeKnown && <MissingKeys missing={data.missing}/>}
            {data && <ModernSection title={t("ui_new.device_keys.list_title")}>
                {devices.length === 0
                    ? <p className="text-sm text-ink-soft">{t("ui_new.device_keys.empty")}</p>
                    : <StoredKeys keys={devices} homeKnown={data.homeKnown}/>}
            </ModernSection>}
        </div>
    </PageComponent>;
};

export const DeviceKeysPage = () => (
    <Suspense fallback={<PageSkeleton cards={2}/>}>
        <DeviceKeysContent/>
    </Suspense>
);
