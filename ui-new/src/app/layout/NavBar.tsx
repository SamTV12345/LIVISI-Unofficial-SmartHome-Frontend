import {NavLink} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {Clock, House, LayoutGrid, MessageSquare, SlidersHorizontal, WifiOff} from "lucide-react";
import {useAllThingsSelect} from "@/app/allThings";
import {useClientState} from "@/app/store";
import {cn} from "@/lib/utils";

const PAGES = [
    {to: "/home", label: "ui_new.nav.home", Icon: House},
    {to: "/devices", label: "ui_new.nav.devices", Icon: LayoutGrid},
    {to: "/automation", label: "ui_new.nav.automation", Icon: Clock},
    {to: "/news", label: "ui_new.nav.news", Icon: MessageSquare}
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
        <div className="flex min-h-16 items-center gap-8 pt-3">
            <NavLink to="/home" className="text-lg font-bold tracking-tight">{t("ui_new.nav.brand")}</NavLink>
            <nav aria-label={t("ui_new.nav.main")} className="hidden flex-1 gap-1 md:flex">
                {PAGES.map(({to, label}) => (
                    <NavLink key={to} to={to} className={({isActive}) => cn(
                        "inline-flex min-h-11 items-center gap-2 rounded-xl px-4 font-medium text-ink-soft hover:text-ink",
                        isActive && "bg-brand font-semibold text-brand-ink hover:text-brand-ink"
                    )}>
                        {t(label)}{to === "/news" && <UnreadCount/>}
                    </NavLink>
                ))}
            </nav>
            <div className="ml-auto flex items-center gap-2">
                {!connected && <span role="status" className="inline-flex items-center gap-2 rounded-full bg-warn px-3 py-1 text-sm font-medium text-warn-ink">
                    <WifiOff size={14} aria-hidden/>{t("ui_new.nav.offline")}
                </span>}
                <NavLink to="/settings" aria-label={t("ui_new.nav.settings")} className={({isActive}) => cn(
                    "grid size-11 place-items-center rounded-xl text-ink-soft hover:text-ink",
                    isActive && "bg-brand text-brand-ink hover:text-brand-ink"
                )}>
                    <SlidersHorizontal size={22} aria-hidden/>
                </NavLink>
            </div>
        </div>

        <nav aria-label={t("ui_new.nav.main")} className="fixed inset-x-0 bottom-0 z-30 grid grid-cols-4 border-t bg-surface px-2 pt-2 pb-[max(0.75rem,env(safe-area-inset-bottom))] md:hidden">
            {PAGES.map(({to, label, Icon}) => (
                <NavLink key={to} to={to} className={({isActive}) => cn(
                    "relative flex flex-col items-center gap-1 py-1.5 text-xs font-medium text-ink-soft",
                    isActive && "font-semibold text-brand-text"
                )}>
                    <Icon size={24} aria-hidden/>{t(label)}
                    {to === "/news" && <span className="absolute top-0 left-1/2 ml-1"><UnreadCount/></span>}
                </NavLink>
            ))}
        </nav>
    </>;
};
