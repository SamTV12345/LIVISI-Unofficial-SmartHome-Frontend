import {useState} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";

/** Keeps the minutes field a sane positive integer. */
const parseMinutes = (text: string): number => {
    const value = Number.parseInt(text, 10);
    return Number.isFinite(value) && value > 0 ? value : 0;
};

const LoggingPageContent = () => {
    const {t} = useTranslation();
    const [minutes, setMinutes] = useState(60);
    const [module, setModule] = useState("");
    const [done, setDone] = useState(false);

    const raise = apiQueryClient.useMutation("post", "/shc/logging", {
        onSuccess: () => setDone(true)
    });

    const activate = () => {
        setDone(false);
        raise.mutate({
            body: {
                expiresAfterMinutes: minutes,
                ...(module.trim() ? {module: module.trim()} : {})
            }
        });
    };

    return <PageComponent title={t("ui_new.logging.page_title")} to="/settings">
        <div className="space-y-4">
            <PageBox title={t("ui_new.logging.title")} description={t("ui_new.logging.description")} variant="gray"/>
            <PageBox>
                <div className="space-y-3 p-2">
                    <label className="block text-xs font-medium text-ink">{t("ui_new.logging.minutes")}
                        <Input value={minutes} onChange={(event) => setMinutes(parseMinutes(event.target.value))}/>
                    </label>
                    <label className="block text-xs font-medium text-ink">{t("ui_new.logging.module")}
                        <Input value={module} onChange={(event) => setModule(event.target.value)}/>
                    </label>
                    {raise.isError && <p className="text-sm text-alarm-text" role="alert">{t("ui_new.logging.failed")}</p>}
                    {done && <p className="text-sm text-ok-ink" role="status">{t("ui_new.logging.done")}</p>}
                    <PrimaryButton status="success" filled
                                   disabled={raise.isPending || minutes <= 0}
                                   onClick={activate}>
                        {t("ui_new.logging.activate")}
                    </PrimaryButton>
                </div>
            </PageBox>
        </div>
    </PageComponent>;
};

export const LoggingPage = () => <LoggingPageContent/>;
