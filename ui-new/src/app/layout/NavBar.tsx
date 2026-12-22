import {NavLink} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {CircleHelp, House, ListChecks, Mail, Settings, ToggleLeft, Plug, WifiOff} from "lucide-react";
import {useAllThingsSelect} from "@/app/allThings";
import {useClientState} from "@/app/store";
import {cn} from "@/lib/utils";

/** The names and their order are those of the controller's own app. */
const PAGES = [
    {to: "/home", label: "ui_new.nav.home", Icon: House},
    {to: "/devices", label: "ui_new.nav.devices", Icon: Plug},
    {to: "/automation", label: "ui_new.nav.automation", Icon: ListChecks},
    {to: "/states", label: "ui_new.nav.states", Icon: ToggleLeft},
    {to: "/news", label: "ui_new.nav.news", Icon: Mail}
] as const;

const SIDE = [
    {to: "/settings", label: "ui_new.nav.settings", Icon: Settings},
    {to: "/help", label: "ui_new.nav.help", Icon: CircleHelp}
] as const;

const UnreadCount = () => {
    const unread = useAllThingsSelect((things) => things.messages?.filter((message) => !message.read).length ?? 0);
    if (unread === 0) return null;
    return <span className="grid h-5 min-w-5 place-items-center rounded-full bg-alarm px-1.5 text-xs font-semibold text-alarm-ink">{unread}</span>;
};

/** The main menu: a line on top on a wide screen, a tab bar under the thumb on a phone. */
export const NavBar = () => {
    const {t} = useTranslation();
    const connected = useClientState((state) => state.socketConnected);

    return <>
        <div className="flex min-h-18 items-center gap-8 border-b-2 border-on">
            <NavLink to="/home" className="text-lg font-bold tracking-tight">{t("ui_new.nav.brand")}</NavLink>
            <nav aria-label={t("ui_new.nav.main")} className="hidden flex-1 gap-1 md:flex">
                {PAGES.map(({to, label}) => (
                    <NavLink key={to} to={to} className={({isActive}) => cn(
                        "inline-flex min-h-11 items-center gap-2 px-3 font-semibold text-ink hover:text-brand-text",
                        isActive && "text-brand-text underline decoration-on decoration-3 underline-offset-8"
                    )}>
                        {t(label)}{to === "/news" && <UnreadCount/>}
                    </NavLink>
                ))}
            </nav>
            <div className="ml-auto flex items-center gap-2">
                {!connected && <span role="status" className="inline-flex items-center gap-2 rounded-full bg-warn px-3 py-1 text-sm font-medium text-warn-ink">
                    <WifiOff size={14} aria-hidden/>{t("ui_new.nav.offline")}
                </span>}
                {SIDE.map(({to, label, Icon}) => (
                    <NavLink key={to} to={to} aria-label={t(label)} title={t(label)} className={({isActive}) => cn(
                        "grid size-11 place-items-center rounded-xl text-ink-soft hover:text-brand-text",
                        isActive && "text-brand-text"
                    )}>
                        <Icon size={23} aria-hidden/>
                    </NavLink>
                ))}
            </div>
        </div>

        <nav aria-label={t("ui_new.nav.main")} className="fixed inset-x-0 bottom-0 z-30 grid grid-cols-5 border-t bg-surface px-1 pt-2 pb-[max(0.75rem,env(safe-area-inset-bottom))] md:hidden">
            {PAGES.map(({to, label, Icon}) => (
                <NavLink key={to} to={to} className={({isActive}) => cn(
                    "relative flex min-w-0 flex-col items-center gap-1 py-1.5 text-[0.6875rem] font-medium text-ink-soft",
                    isActive && "font-semibold text-brand-text"
                )}>
                    <Icon size={24} aria-hidden/>{t(label)}
                    {to === "/news" && <span className="absolute top-0 left-1/2 ml-1"><UnreadCount/></span>}
                </NavLink>
            ))}
        </nav>
    </>;
};
