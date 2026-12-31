import {Suspense, type FormEvent, useState} from "react";
import {useTranslation} from "react-i18next";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {queryClient} from "@/app/queryClient";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Notice} from "@/components/ui/Notice";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {ExposureSwitch} from "@/features/settings/ExposureSwitch";
import {HomeKitDeviceList} from "@/features/settings/homekit/HomeKitDeviceList";
import {selectedCount} from "@/features/settings/homekit/homekitModel";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";
import {toast} from "@/lib/useToast";

const PATH = {params: {path: {protocol: "mqtt"}}};
const SETTINGS_KEY = apiQueryClient.queryOptions("get", "/mqtt/settings").queryKey;
/** So often the page looks how the connection is. */
const STATUS_POLL_MS = 3000;

type Mqtt = components["schemas"]["MqttDoc"];

const Connection = ({mqtt: {host, connected, error}}: {mqtt: Mqtt}) => {
    const {t} = useTranslation();
    if (connected) return <Notice tone="ok">{t("ui_new.mqtt.connected", {host})}</Notice>;
    if (error) return <Notice tone="alarm">{t("ui_new.mqtt.not_connected", {error, interpolation: {escapeValue: false}})}</Notice>;
    return <Notice tone="warn">{t("ui_new.mqtt.connecting", {host})}</Notice>;
};

const BrokerForm = ({mqtt}: {mqtt: Mqtt}) => {
    const {t} = useTranslation();
    const {host, port, tls, username} = mqtt;
    const [draft, setDraft] = useState({host, port: String(port), tls, username, password: ""});
    const change = (changes: Partial<typeof draft>) => setDraft((before) => ({...before, ...changes}));
    const save = apiQueryClient.useMutation("put", "/mqtt/settings", {
        meta: {failed: t("ui_new.mqtt.save_failed")},
        onSuccess: (saved) => {
            queryClient.setQueryData(SETTINGS_KEY, saved);
            change({host: saved.host, password: ""});
            toast({title: t("ui_new.mqtt.saved")});
        }
    });
    const submit = (event: FormEvent) => {
        event.preventDefault();
        const {password, ...rest} = draft;
        save.mutate({body: {...rest, port: Number(draft.port), ...(password && {password})}});
    };
    return <form className="grid gap-4 sm:grid-cols-2" onSubmit={submit}>
        <label className="space-y-1">
            <span className="font-medium">{t("ui_new.mqtt.host")}</span>
            <Input value={draft.host} placeholder={t("ui_new.mqtt.host_hint")} autoCapitalize="none" spellCheck={false} required onChange={({target}) => change({host: target.value})}/>
        </label>
        <label className="space-y-1">
            <span className="font-medium">{t("ui_new.mqtt.port")}</span>
            <Input type="number" min={1} max={65535} required value={draft.port} onChange={({target}) => change({port: target.value})}/>
        </label>
        <label className="space-y-1">
            <span className="font-medium">{t("ui_new.mqtt.username")}</span>
            <Input value={draft.username} autoComplete="off" autoCapitalize="none" onChange={({target}) => change({username: target.value})}/>
        </label>
        <label className="space-y-1">
            <span className="font-medium">{t("ui_new.mqtt.password")}</span>
            <Input type="password" autoComplete="new-password" value={draft.password} placeholder={mqtt.hasPassword && draft.host === mqtt.host ? t("ui_new.mqtt.password_kept") : undefined} onChange={({target}) => change({password: target.value})}/>
        </label>
        <label className="flex items-center gap-3">
            <input type="checkbox" className="size-5 accent-brand" checked={draft.tls} onChange={({target}) => change({tls: target.checked})}/>
            {t("ui_new.mqtt.tls")}
        </label>
        <div className="sm:text-right"><PrimaryButton filled type="submit" disabled={save.isPending}>{t("ui_new.mqtt.save")}</PrimaryButton></div>
    </form>;
};

const MqttPageContent = () => {
    const {t} = useTranslation();
    const {data: exposure} = apiQueryClient.useSuspenseQuery("get", "/exposure/{protocol}", PATH);
    const {data: mqtt} = apiQueryClient.useSuspenseQuery("get", "/mqtt/settings", undefined, {refetchInterval: exposure.active && STATUS_POLL_MS});
    const select = apiQueryClient.useMutation("put", "/exposure/{protocol}/{device}", {
        meta: {failed: t("ui_new.mqtt.change_failed")},
        onSuccess: () => queryClient.invalidateQueries({queryKey: apiQueryClient.queryOptions("get", "/exposure/{protocol}", PATH).queryKey})
    });
    return <PageComponent title={t("ui_new.mqtt.page_title")} to="/settings" subtitle={t("ui_new.mqtt.hero_subtitle")}>
        <div className="space-y-5">
            <ExposureSwitch protocol="mqtt" name="MQTT" active={exposure.active} onSwitched={() => queryClient.invalidateQueries({queryKey: SETTINGS_KEY})}/>
            {exposure.active && <>
                <ModernSection title={t("ui_new.mqtt.broker")}>
                    <div className="space-y-5">
                        {mqtt.host && <Connection mqtt={mqtt}/>}
                        <BrokerForm mqtt={mqtt}/>
                    </div>
                </ModernSection>
                <ModernSection
                    title={t("ui_new.mqtt.devices")}
                    description={t("ui_new.mqtt.devices_hint")}
                    actionSlot={<span className="text-ink-soft">{t("ui_new.mqtt.count", {count: selectedCount(exposure.devices)})}</span>}
                >
                    <HomeKitDeviceList
                        devices={exposure.devices}
                        busy={select.isPending}
                        label={(name) => t("ui_new.mqtt.toggle_label", {name})}
                        onToggle={(device, selected) => select.mutate({params: {path: {protocol: "mqtt", device: device.id}}, body: {selected}})}
                    />
                </ModernSection>
            </>}
        </div>
    </PageComponent>;
};

export const MqttPage = () => <Suspense fallback={<PageSkeleton cards={3}/>}><MqttPageContent/></Suspense>;
