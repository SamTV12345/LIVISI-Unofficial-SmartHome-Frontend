import {Suspense, type ReactNode} from "react";
import {Link, useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {ChevronRight, HardDrive, LogOut} from "lucide-react";
import {useAllThingsSelect} from "@/app/allThings";
import {queryClient} from "@/app/queryClient";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {useControllerDiagnostics} from "@/features/settings/useControllerDiagnostics";
import {clearAuthorizationHeader} from "@/lib/api/authHeaderStore";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {formatPercent} from "@/lib/format";
import {cn} from "@/lib/utils";

type SettingsEntry = {
    /** The key of the title under `ui_new.settings.entries`, the text under it is `<key>_hint`. */
    key: string,
    to: string,
    value?: ReactNode,
    danger?: boolean
};

/** Whether a bridge to another ecosystem is on. Comes in later; the page does not wait for it. */
const ExposureState = ({protocol}: {protocol: "matter" | "homekit" | "mqtt"}) => {
    const {t} = useTranslation();
    const {data} = apiQueryClient.useQuery("get", "/exposure/{protocol}", {params: {path: {protocol}}}, {retry: false});
    return data ? t(data.active ? "ui_new.common.on" : "ui_new.common.off") : null;
};

const SettingsGroup = ({name, entries}: {name: string, entries: SettingsEntry[]}) => {
    const {t} = useTranslation();
    return <section aria-labelledby={`settings-${name}`}>
        <h2 id={`settings-${name}`} className="mb-2.5 text-lg font-semibold tracking-tight">{t(`ui_new.settings.groups.${name}`)}</h2>
        <ul className="divide-y rounded-2xl bg-surface px-5 py-1">
            {entries.map((entry) => <li key={entry.to}>
                <Link to={entry.to} className="group flex min-h-16 items-center gap-3 py-2.5">
                    <span className="min-w-0 flex-1">
                        <span className={cn("block font-semibold group-hover:underline", entry.danger && "text-alarm-text")}>{t(`ui_new.settings.entries.${entry.key}`)}</span>
                        <span className="block text-sm text-ink-soft">{t(`ui_new.settings.entries.${entry.key}_hint`)}</span>
                    </span>
                    <span className="text-ink-soft tabular-nums">{entry.value}</span>
                    <ChevronRight size={18} aria-hidden className="shrink-0 text-ink-soft"/>
                </Link>
            </li>)}
        </ul>
    </section>;
};

const Diagnostics = () => {
    const {t} = useTranslation();
    const diagnostics = useControllerDiagnostics();
    const values = (["cpu", "memory", "disk"] as const).flatMap((key) => {
        const value = diagnostics?.[key];
        return value === undefined ? [] : [{key, value}];
    });
    if (values.length === 0) return null;
    return <section aria-labelledby="diagnostics" className="rounded-2xl bg-surface p-5">
        <h2 id="diagnostics" className="mb-4 text-lg font-semibold tracking-tight">{t("ui_new.controller.title")}</h2>
        <dl className="grid gap-5 sm:grid-cols-3">
            {values.map(({key, value}) => <div key={key}>
                <div className="flex justify-between gap-3">
                    <dt className="text-ink-soft">{t(`ui_new.controller.${key}`)}</dt>
                    <dd className="font-semibold tabular-nums">{formatPercent(value)}</dd>
                </div>
                <div aria-hidden className="mt-2 h-2 overflow-hidden rounded-full bg-line">
                    <div className="h-full rounded-full bg-brand" style={{width: `${Math.min(100, Math.max(0, value))}%`}}/>
                </div>
            </div>)}
        </dl>
    </section>;
};

const SettingsPageContent = () => {
    const navigate = useNavigate();
    const {t} = useTranslation();
    const {data: usbStorage} = apiQueryClient.useSuspenseQuery("get", "/usb_storage");
    const rooms = useAllThingsSelect((things) => things.locations?.length ?? 0);
    const unmount = apiQueryClient.useMutation("get", "/unmount", {
        onSuccess: () => {
            queryClient.setQueryData(apiQueryClient.queryOptions("get", "/usb_storage").queryKey, {external_storage: false});
        }
    });

    const logout = () => {
        localStorage.removeItem("auth");
        sessionStorage.removeItem("auth");
        clearAuthorizationHeader();
        void navigate("/logincom");
    };

    const groups: Record<string, SettingsEntry[]> = {
        connect: [
            {key: "matter", to: "/settings/matter", value: <ExposureState protocol="matter"/>},
            {key: "homekit", to: "/settings/homekit", value: <ExposureState protocol="homekit"/>},
            {key: "mqtt", to: "/settings/mqtt", value: <ExposureState protocol="mqtt"/>},
            {key: "receiver", to: "/settings/receiver"},
            {key: "email", to: "/settings/email"},
            {key: "notifications", to: "/settings/notifications"},
            {key: "monitoring", to: "/settings/sentry"},
            {key: "watchdog", to: "/settings/watchdog"},
            {key: "services", to: "/services"}
        ],
        controller: [
            {key: "network", to: "/settings/network"},
            {key: "lan", to: "/settings/lan"},
            {key: "wlan", to: "/settings/wlan"},
            {key: "general", to: "/settings/general"},
            {key: "controller", to: "/settings/controller"},
            {key: "logging", to: "/settings/logging"}
        ],
        home: [
            {key: "rooms", to: "/settings/deviceLocations", value: rooms},
            {key: "drivers", to: "/settings/deviceDrivers"},
            {key: "keys", to: "/settings/keys"},
            {key: "localTokens", to: "/settings/local-tokens"},
            {key: "states", to: "/states/all"}
        ],
        maintenance: [
            {key: "restore", to: "/settings/restore"},
            {key: "events", to: "/settings/events"},
            {key: "help", to: "/help"},
            {key: "imprint", to: "/settings/imprint"},
            {key: "reset", to: "/settings/factory-reset", danger: true}
        ]
    };

    return <PageComponent
        title={t("ui_new.settings.page_title")}
        actionButton={<PrimaryButton className="w-auto" onClick={logout}><LogOut size={18} aria-hidden/>{t("ui_new.settings.logout")}</PrimaryButton>}
    >
        <div className="grid gap-6 md:grid-cols-2">
            {Object.entries(groups).map(([name, entries]) => <SettingsGroup key={name} name={name} entries={entries}/>)}
        </div>
        <Diagnostics/>
        <PrimaryButton className="w-auto self-start" disabled={!usbStorage?.external_storage || unmount.isPending} onClick={() => unmount.mutate({})}>
            <HardDrive size={18} aria-hidden/>{t("ui_new.settings.eject_usb")}
        </PrimaryButton>
    </PageComponent>;
};

export const SettingsPage = () => <Suspense fallback={<PageSkeleton cards={4}/>}><SettingsPageContent/></Suspense>;
