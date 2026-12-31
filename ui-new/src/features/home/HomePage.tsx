import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {isShown} from "@/features/devices/deviceModel";
import {statusText} from "@/features/devices/deviceTexts";
import {deviceLink} from "@/features/devices/useSelectedDevice";
import {AreaBand} from "@/features/home/AreaBand";
import {homeAreas, homeOverview, homeScenarios, recentChanges, type HomeOverview} from "@/features/home/homeModel";
import {ProblemBanner} from "@/features/home/ProblemBanner";
import {ScenarioButtons} from "@/features/home/ScenarioButtons";
import {useOpenAreas} from "@/features/home/useOpenAreas";
import {formatTime} from "@/lib/timeUtils";
import type {Device} from "@/models/Device";

const RECENT = 5;

/** The home in one sentence, e.g. „Eine Heizung läuft, zwei Geräte sind an.“ */
const useHeadline = ({climates, switchables, heating, on}: HomeOverview): string => {
    const {t} = useTranslation();
    const parts = [
        climates.length > 0 && t("ui_new.home.heating", {count: heating}),
        switchables.length > 0 && t("ui_new.home.on", {count: on})
    ].filter((part): part is string => Boolean(part));
    if (parts.length === 0) return t("ui_new.home.welcome");
    const sentence = parts.join(", ");
    return `${sentence.charAt(0).toUpperCase()}${sentence.slice(1)}.`;
};

const useContactsText = ({contacts, openContacts}: HomeOverview): string | undefined => {
    const {t, i18n} = useTranslation();
    if (contacts === 0) return undefined;
    if (openContacts.length === 0) return t("ui_new.home.all_closed");
    const names = new Intl.ListFormat(i18n.language).format(openContacts.map((device) => device.config.name));
    return t("ui_new.home.open", {count: openContacts.length, names});
};

const RecentChanges = ({devices}: {devices: Device[]}) => {
    const {t, i18n} = useTranslation();
    const changes = recentChanges(devices, RECENT);
    if (changes.length === 0) return null;
    return <section aria-labelledby="recent" className="flex flex-col gap-3.5 rounded-2xl bg-surface p-5">
        <div className="flex items-baseline justify-between gap-3">
            <h2 id="recent" className="text-lg font-semibold tracking-tight">{t("ui_new.home.recent")}</h2>
            <Link to="/news" className="text-sm font-semibold text-brand-text underline underline-offset-4">{t("ui_new.home.all_messages")}</Link>
        </div>
        <ol className="flex flex-col gap-3">
            {changes.map(({device, time}) => <li key={device.id}>
                <Link to={deviceLink(device.id)} className="flex gap-3.5 hover:underline">
                    <time dateTime={time} className="min-w-12 shrink-0 text-ink-soft tabular-nums">{formatTime(time)}</time>
                    <span className="min-w-0">{device.config.name}: {statusText(device, t, i18n.language)}</span>
                </Link>
            </li>)}
        </ol>
    </section>;
};

export const HomePage = () => {
    const {t} = useTranslation();
    const {devices: all = {}, interactions = []} = useAllThings();
    const devices = Object.values(all);
    const overview = homeOverview(devices);
    const headline = useHeadline(overview);
    const contacts = useContactsText(overview);
    const areas = homeAreas(devices);
    const {open, toggle} = useOpenAreas();

    return <div className="flex flex-col gap-6 pt-6 md:gap-8 md:pt-8">
        <title>{`${t("ui_new.nav.home")} – SmartHome`}</title>
        <header className="flex flex-wrap items-end justify-between gap-x-12 gap-y-5">
            <div className="min-w-0 flex-1 basis-80">
                <h1 className="text-3xl leading-[1.1] font-semibold tracking-tight text-balance md:text-[2.75rem]">{headline}</h1>
                {contacts && <p className="mt-3 text-ink-soft md:text-lg">{contacts}</p>}
            </div>
            <ScenarioButtons scenarios={homeScenarios(interactions)}/>
        </header>

        <ProblemBanner devices={devices.filter(isShown)}/>

        <div className="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_22rem]">
            {areas.length > 0 && <div className="overflow-hidden rounded-2xl">
                {areas.map(({area, devices: inArea}, index) => (
                    <AreaBand key={area} area={area} devices={inArea} shade={index / Math.max(1, areas.length - 1)} open={open.includes(area)} onToggle={() => toggle(area)}/>
                ))}
            </div>}
            <RecentChanges devices={devices}/>
        </div>

        {devices.filter(isShown).length === 0 && <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">
            {t("ui_new.devices.none_yet")}{" "}
            <Link to="/devices/add" className="font-semibold text-brand-text underline underline-offset-4">{t("ui_new.add_device.open")}</Link>
        </p>}
    </div>;
};
