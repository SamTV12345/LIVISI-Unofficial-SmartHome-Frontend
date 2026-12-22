import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {useTranslation} from "react-i18next";

export const HelpPage = () => {
    const {t} = useTranslation();

    return <PageComponent title={t("ui_new.help.title")} to="/settings">
        <div className="space-y-4">
            <PageBox title={t("ui_new.help.about_project_title")} to="/settings/imprint" description={t("ui_new.help.about_project_description")}/>
            <PageBox title={t("ui_new.help.devices_title")} to="/help/devices" description={t("ui_new.help.devices_description")}/>
            <PageBox title={t("ui_new.help.troubleshooting_title")} to="/help/errors" description={t("ui_new.help.troubleshooting_description")}/>
        </div>
    </PageComponent>
}

