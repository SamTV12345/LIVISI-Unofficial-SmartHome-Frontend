import {useTranslation} from "react-i18next";
import {PageBox} from "@/components/ui/PageBox";
import {PageComponent} from "@/components/ui/PageComponent";

const PROJECT = "https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend";

export const AboutPage = () => {
    const {t} = useTranslation();

    return <PageComponent title={t("ui_new.help.about_project_title")} to="/help">
        <div className="space-y-4 p-4 md:p-6">
            <PageBox title={t("ui_new.about.project_title")}>
                <a className="break-all text-cyan-700 hover:underline" target="_blank" rel="noreferrer" href={PROJECT}>{PROJECT}</a>
            </PageBox>
            <PageBox title={t("ui_new.about.developer_title")}>SamTV12345</PageBox>
        </div>
    </PageComponent>;
};
