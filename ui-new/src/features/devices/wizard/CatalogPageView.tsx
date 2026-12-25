import {TriangleAlert} from "lucide-react";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {NextButton, PageCard} from "@/features/devices/pluginPages/parts";
import {PluginFormPage} from "@/features/devices/pluginPages/PluginFormPage";
import type {PluginForm, PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import type {CatalogPage} from "@/features/devices/wizard/catalog";
import {RichText} from "@/features/devices/wizard/richText";

type CatalogPageViewProps = Omit<PluginPageProps<PluginForm>, "form"> & {page: CatalogPage};

/** One page of a plugin: its instructions, or a form of its own. */
export const CatalogPageView = ({page, ...props}: CatalogPageViewProps) => {
    const {t} = useTranslation();
    if ("html" in page) {
        return <PageCard>
            <RichText html={page.html}/>
            <NextButton onClick={() => props.onNext()}/>
        </PageCard>;
    }
    if (page.custom === "NetAtmoInclusionPage") {
        return <PageCard>
            <Notice tone="warn" className="flex items-start gap-2">
                <TriangleAlert size={16} className="mt-1 shrink-0" aria-hidden/>
                <span>{t("ui_new.device_wizard.custom_step", {page: page.custom})}</span>
            </Notice>
            <NextButton onClick={() => props.onNext()}/>
        </PageCard>;
    }
    return <PluginFormPage {...props} form={page}/>;
};
