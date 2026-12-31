import {Suspense} from "react";
import {useTranslation} from "react-i18next";
import {Link} from "react-router-dom";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {queryClient} from "@/app/queryClient";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageComponent} from "@/components/ui/PageComponent";
import {Switch} from "@/components/ui/Switch";
import {apiQueryClient} from "@/lib/api/openapiClient";
import type {components} from "@/lib/api/schema";

type Settings = components["schemas"]["WatchdogSettingsDoc"];
type Trouble = components["schemas"]["TroubleDoc"];

const KEY = apiQueryClient.queryOptions("get", "/watchdog").queryKey;
const POLL_MS = 60_000;
const WATCHED = ["controller", "devices", "heating"] as const;
const WAYS = ["push", "sms", "sentry"] as const;

const TroubleRow = ({trouble: {kind, device, name, room, since, told}}: {trouble: Trouble}) => {
    const {t, i18n} = useTranslation();
    const time = new Date(since).toLocaleString(i18n.language, {dateStyle: "short", timeStyle: "short"});
    const text = t(`ui_new.watchdog.trouble_${kind}`, {name: room ? `${name} (${room})` : name, interpolation: {escapeValue: false}});
    return <li className="py-3">
        <span className="block font-semibold">{device ? <Link className="hover:underline" to={`/devices/${device}`}>{text}</Link> : text}</span>
        <span className="block text-sm text-ink-soft">{t("ui_new.watchdog.since", {time})}{!told && `, ${t("ui_new.watchdog.not_told")}`}</span>
    </li>;
};

type ChoicesProps = {
    names: readonly (keyof Settings)[],
    settings: Settings,
    busy: boolean,
    onChange: (changes: Partial<Settings>) => void
};

const Choices = ({names, settings, busy, onChange}: ChoicesProps) => {
    const {t} = useTranslation();
    return <ul className="divide-y">
        {names.map((name) => <li key={name} className="flex items-center gap-4 py-2">
            <span className="min-w-0 flex-1">
                <span className="block font-semibold">{t(`ui_new.watchdog.${name}`)}</span>
                <span className="block text-sm text-ink-soft">{t(`ui_new.watchdog.${name}_hint`)}</span>
            </span>
            <Switch label={t(`ui_new.watchdog.${name}`)} checked={settings[name]} disabled={busy} onChange={(on) => onChange({[name]: on})}/>
        </li>)}
    </ul>;
};

const Content = () => {
    const {t} = useTranslation();
    const {data: {settings, troubles}} = apiQueryClient.useSuspenseQuery("get", "/watchdog", undefined, {staleTime: 0, refetchInterval: POLL_MS});
    const save = apiQueryClient.useMutation("put", "/watchdog", {
        meta: {failed: t("ui_new.watchdog.save_failed")},
        onSuccess: (saved) => queryClient.setQueryData(KEY, saved)
    });
    const change = (changes: Partial<Settings>) => save.mutate({body: {...settings, ...changes}});
    return <PageComponent title={t("ui_new.watchdog.title")} to="/settings" subtitle={t("ui_new.watchdog.subtitle")}>
        <div className="space-y-5">
            <ModernSection title={t("ui_new.watchdog.now")}>
                {troubles.length === 0
                    ? <p className="text-ink-soft">{t("ui_new.watchdog.all_fine")}</p>
                    : <ul className="divide-y">{troubles.map((trouble) => <TroubleRow key={trouble.kind + trouble.device} trouble={trouble}/>)}</ul>}
            </ModernSection>
            <ModernSection title={t("ui_new.watchdog.watch")}>
                <Choices names={WATCHED} settings={settings} busy={save.isPending} onChange={change}/>
            </ModernSection>
            <ModernSection title={t("ui_new.watchdog.ways")}>
                <Choices names={WAYS} settings={settings} busy={save.isPending} onChange={change}/>
            </ModernSection>
        </div>
    </PageComponent>;
};

export const WatchdogPage = () => <Suspense fallback={<PageSkeleton cards={3}/>}><Content/></Suspense>;
