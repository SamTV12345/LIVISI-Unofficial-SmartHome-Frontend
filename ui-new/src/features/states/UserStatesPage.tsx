import {useEffect} from "react";
import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {PageComponent} from "@/components/ui/PageComponent";
import {isUserState} from "@/features/devices/deviceModel";
import {NewUserState} from "@/features/states/NewUserState";
import {UserStateRow} from "@/features/states/UserStateRow";

const RETRY_MS = 2_000;

/** The states that scenarios can ask for, like "on holiday". */
export const UserStatesPage = () => {
    const {t} = useTranslation();
    const {devices = {}} = useAllThings();
    const states = Object.values(devices).filter(isUserState).sort((a, b) => a.config.name.localeCompare(b.config.name));

    // The controller sets up what can be switched on its own time, shortly after it took over a new state.
    const waiting = states.some((device) => !device.capabilityState?.length);
    useEffect(() => {
        if (!waiting) return;
        const timer = setInterval(() => void invalidateAllThings(), RETRY_MS);
        return () => clearInterval(timer);
    }, [waiting]);

    return <PageComponent title={t("ui_new.user_states.title")} subtitle={t("ui_new.user_states.subtitle")}>
        {states.length > 0
            ? <ul className="divide-y overflow-hidden rounded-2xl bg-surface">{states.map((device) => <UserStateRow key={device.id} device={device}/>)}</ul>
            : <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.user_states.none")}</p>}
        <NewUserState/>
        <Link to="/states/all" className="self-start font-semibold text-brand-text underline underline-offset-4">{t("ui_new.user_states.all_values")}</Link>
    </PageComponent>;
};
