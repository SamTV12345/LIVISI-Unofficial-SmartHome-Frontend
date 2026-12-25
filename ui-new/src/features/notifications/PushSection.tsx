import {useEffect, useState} from "react";
import {useMutation} from "@tanstack/react-query";
import {Smartphone, Trash2} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {currentSubscription, deviceIdOf, deviceNameOf, isPushSupported, PushDenied, registrationOf, subscribe} from "@/features/notifications/pushSubscription";
import {refreshNotifications, useTestMessage} from "@/features/notifications/useNotifications";
import {apiQueryClient, openapiFetchClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";
import {toast} from "@/lib/useToast";

/** Which of the devices is this browser. */
const useOwnDevice = () => {
    const [own, setOwn] = useState<string>();
    useEffect(() => {
        let gone = false;
        void currentSubscription().then((subscription) => subscription && deviceIdOf(subscription.endpoint)).then((id) => {
            if (id && !gone) setOwn(id);
        });
        return () => {
            gone = true;
        };
    }, []);
    return [own, setOwn] as const;
};

export const PushSection = ({push}: {push: components["schemas"]["PushDoc"]}) => {
    const {t, i18n} = useTranslation();
    const [own, setOwn] = useOwnDevice();
    const isOn = push.devices.some((device) => device.id === own);

    const turnOn = useMutation({
        mutationFn: async () => {
            const subscription = await subscribe(push.public_key);
            await openapiFetchClient.POST("/notifications/push", {body: registrationOf(subscription, deviceNameOf(navigator.userAgent))});
            return deviceIdOf(subscription.endpoint);
        },
        meta: {failed: false},
        onSuccess: (id) => {
            setOwn(id);
            void refreshNotifications();
        },
        onError: (error) => toast({
            variant: "destructive", duration: 10_000, title: t("ui_new.notifications.push_failed"),
            description: t(error instanceof PushDenied ? "ui_new.notifications.push_denied" : "ui_new.notifications.push_unreachable")
        })
    });
    const forget = apiQueryClient.useMutation("delete", "/notifications/push/{device}", {
        meta: {failed: t("ui_new.notifications.forget_failed")},
        onSuccess: async (_answer, {params}) => {
            if (params.path.device === own) await (await currentSubscription())?.unsubscribe();
            await refreshNotifications();
        }
    });
    const test = useTestMessage("push");

    return <ModernSection title={t("ui_new.notifications.push_title")} description={t("ui_new.notifications.push_text")} icon={<Smartphone size={16} aria-hidden/>}>
        <div className="space-y-4">
            {!isPushSupported() && <p className="text-sm text-ink">{t("ui_new.notifications.push_unsupported")}</p>}
            {isPushSupported() && !isOn && <PrimaryButton filled disabled={turnOn.isPending} onClick={() => turnOn.mutate()}>
                {t("ui_new.notifications.push_on")}
            </PrimaryButton>}
            {push.devices.length > 0 && <>
                <ul aria-label={t("ui_new.notifications.devices")} className="divide-y rounded-xl border">
                    {push.devices.map((device) => <li key={device.id} className="flex min-h-14 items-center gap-3 py-1 pr-1 pl-4">
                        <span className="min-w-0 flex-1">
                            <span className="block font-medium">{device.name}{device.id === own && ` (${t("ui_new.notifications.this_device")})`}</span>
                            <span className="block text-sm text-ink-soft">{t("ui_new.notifications.since", {date: new Date(device.added_at).toLocaleDateString(i18n.language)})}</span>
                        </span>
                        <button type="button" aria-label={t("ui_new.rule_editor.remove_further", {name: device.name})} disabled={forget.isPending}
                                className="grid size-11 shrink-0 place-items-center rounded-xl text-alarm-text hover:bg-surface-soft"
                                onClick={() => forget.mutate({params: {path: {device: device.id}}})}>
                            <Trash2 size={18}/>
                        </button>
                    </li>)}
                </ul>
                <PrimaryButton disabled={test.isPending} onClick={test.send}>{t("ui_new.notifications.push_test")}</PrimaryButton>
            </>}
        </div>
    </ModernSection>;
};
