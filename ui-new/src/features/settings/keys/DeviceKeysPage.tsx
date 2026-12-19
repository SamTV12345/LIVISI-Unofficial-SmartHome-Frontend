import {ChangeEvent, Suspense, useRef} from "react";
import {useMutation, useQueryClient} from "@tanstack/react-query";
import {useTranslation} from "react-i18next";
import {Download, KeyRound, Upload} from "lucide-react";
import {PageComponent} from "@/components/ui/PageComponent";
import {ModernHero, ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {ApiError, apiQueryClient, openapiFetchClient} from "@/lib/api/openapiClient";

/** A rejected list says in its body which line is wrong. */
const reasonOf = (error: unknown): string | undefined =>
    error instanceof ApiError && error.status === 400 && error.responseText ? error.responseText : undefined;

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
        }
    });

    const chosen = async (event: ChangeEvent<HTMLInputElement>) => {
        const file = event.target.files?.[0];
        event.target.value = "";
        if (file) {
            upload.mutate(await file.text());
        }
    };

    const devices = data?.devices ?? [];
    const rejection = reasonOf(upload.error);

    return <PageComponent title={t("ui_new.device_keys.page_title")} to="/settings">
        <div className="space-y-5 p-4 md:p-6">
            <ModernHero
                title={t("ui_new.device_keys.page_title")}
                subtitle={t("ui_new.device_keys.hero_subtitle")}
                badges={data ? [{label: t("ui_new.device_keys.badge_count", {count: devices.length}), icon: <KeyRound size={14}/>}] : []}
            />
            {!data && !error && <PageSkeleton cards={1}/>}
            {error && <p role="alert" className="text-sm text-red-600">{t("ui_new.device_keys.load_failed")}</p>}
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
                {upload.isSuccess && <p role="status" className="mt-3 text-sm text-emerald-700 dark:text-emerald-400">
                    {t("ui_new.device_keys.stored", {count: upload.data?.stored ?? 0})}
                </p>}
                {upload.isError && <p role="alert" className="mt-3 text-sm text-red-600">
                    {rejection ? t("ui_new.device_keys.rejected", {reason: rejection}) : t("ui_new.device_keys.upload_failed")}
                </p>}
                {download.isError && <p role="alert" className="mt-3 text-sm text-red-600">{t("ui_new.device_keys.download_failed")}</p>}
            </ModernSection>}
            {data && <ModernSection title={t("ui_new.device_keys.list_title")}>
                {devices.length === 0
                    ? <p className="text-sm text-slate-600 dark:text-slate-300">{t("ui_new.device_keys.empty")}</p>
                    : <ul className="divide-y divide-gray-100 text-sm dark:divide-slate-800">
                        {devices.map((device) => <li key={device.serialNo} className="flex justify-between gap-3 py-2">
                            <span className="font-mono text-gray-900 dark:text-slate-100">{device.serialNo}</span>
                            <span className="font-mono text-slate-500 dark:text-slate-400">{device.sgtin}</span>
                        </li>)}
                    </ul>}
            </ModernSection>}
        </div>
    </PageComponent>;
};

export const DeviceKeysPage = () => (
    <Suspense fallback={<PageSkeleton cards={2}/>}>
        <DeviceKeysContent/>
    </Suspense>
);
