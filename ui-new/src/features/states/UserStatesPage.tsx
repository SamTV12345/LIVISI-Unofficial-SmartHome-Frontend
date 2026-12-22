import {Link} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {PageComponent} from "@/components/ui/PageComponent";
import {isUserState} from "@/features/devices/deviceModel";
import {UserStateRow} from "@/features/states/UserStateRow";

/** The states that scenarios can ask for, like "on holiday". */
export const UserStatesPage = () => {
    const {t} = useTranslation();
    const {devices = {}} = useAllThings();
    const states = Object.values(devices).filter(isUserState).sort((a, b) => a.config.name.localeCompare(b.config.name));

    return <PageComponent title={t("ui_new.user_states.title")} subtitle={t("ui_new.user_states.subtitle")}>
        {states.length > 0
            ? <ul className="divide-y overflow-hidden rounded-2xl bg-surface">{states.map((device) => <UserStateRow key={device.id} device={device}/>)}</ul>
            : <p className="rounded-2xl bg-surface p-8 text-center text-ink-soft">{t("ui_new.user_states.none")}</p>}
        <Link to="/states/all" className="self-start font-semibold text-brand-text underline underline-offset-4">{t("ui_new.user_states.all_values")}</Link>
    </PageComponent>;
};
