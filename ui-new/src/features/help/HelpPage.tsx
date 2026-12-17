import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {useTranslation} from "react-i18next";

export const HelpPage = () => {
    const {t} = useTranslation();

    return <PageComponent title={t("ui_new.help.title")}>
        <div className="space-y-4 p-4 md:p-6">
            <PageBox title={t("ui_new.help.about_project_title")} to="/settings/imprint" description={t("ui_new.help.about_project_description")}>

            </PageBox>
            <PageBox title={t("ui_new.help.devices_title")} to="/help/devices" description={t("ui_new.help.devices_description")}>

            </PageBox>
            <PageBox title={t("ui_new.help.troubleshooting_title")} to="/help/errors" description={t("ui_new.help.troubleshooting_description")}>

            </PageBox>
        </div>
    </PageComponent>
}

