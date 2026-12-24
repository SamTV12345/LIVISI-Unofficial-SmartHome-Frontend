import {useState} from "react";
import {useTranslation} from "react-i18next";
import {PageComponent} from "@/components/ui/PageComponent";
import {PageBox} from "@/components/ui/PageBox";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {apiQueryClient} from "@/lib/api/openapiClient";

const selectClassName = "mt-1 w-full rounded-lg border border-line bg-surface px-3 py-2 text-sm text-ink";

/** Serilog levels the CoSip add-in understands (0=Verbose … 5=Fatal). */
const LEVELS = [0, 1, 2, 3, 4, 5] as const;

/**
 * The add-in logging groups (the shared `LoggingGroups` enum, so the same for
 * every add-in). DeviceCommunication covers device inclusion and the key
 * exchange.
 */
const GROUPS = [
    "DeviceCommunication",
    "BackendCommunication",
    "Configuration",
    "StartupInitializationUpdate"
] as const;

/** Keeps the minutes field a sane positive integer. */
const parseMinutes = (text: string): number => {
    const value = Number.parseInt(text, 10);
    return Number.isFinite(value) && value > 0 ? value : 0;
};

const LoggingPageContent = () => {
    const {t} = useTranslation();
    const [target, setTarget] = useState<"core" | "cosip">("core");
    const [minutes, setMinutes] = useState(60);
    const [module, setModule] = useState("");
    const [level, setLevel] = useState(0);
    const [group, setGroup] = useState<(typeof GROUPS)[number]>("DeviceCommunication");
    const [done, setDone] = useState(false);

    const raise = apiQueryClient.useMutation("post", "/shc/logging", {
        onSuccess: () => setDone(true)
    });

    const activate = () => {
        setDone(false);
        const body = target === "cosip"
            ? {target, level, logging_group: group}
            : {target, expiresAfterMinutes: minutes, ...(module.trim() ? {module: module.trim()} : {})};
        raise.mutate({body});
    };

    return <PageComponent title={t("ui_new.logging.page_title")} to="/settings">
        <div className="space-y-4">
            <PageBox title={t("ui_new.logging.title")} description={t("ui_new.logging.description")} variant="gray"/>
            <PageBox>
                <div className="space-y-3 p-2">
                    <label className="block text-xs font-medium text-ink">{t("ui_new.logging.target")}
                        <select className={selectClassName} value={target}
                                onChange={(event) => setTarget(event.target.value as "core" | "cosip")}>
                            <option value="core">{t("ui_new.logging.target_core")}</option>
                            <option value="cosip">{t("ui_new.logging.target_cosip")}</option>
                        </select>
                    </label>

                    {target === "core" ? <>
                        <label className="block text-xs font-medium text-ink">{t("ui_new.logging.minutes")}
                            <Input value={minutes} onChange={(event) => setMinutes(parseMinutes(event.target.value))}/>
                        </label>
                        <label className="block text-xs font-medium text-ink">{t("ui_new.logging.module")}
                            <Input value={module} onChange={(event) => setModule(event.target.value)}/>
                        </label>
                    </> : <>
                        <label className="block text-xs font-medium text-ink">{t("ui_new.logging.group")}
                            <select className={selectClassName} value={group}
                                    onChange={(event) => setGroup(event.target.value as (typeof GROUPS)[number])}>
                                {GROUPS.map((value) => <option key={value} value={value}>{t(`ui_new.logging.group_${value}`)}</option>)}
                            </select>
                        </label>
                        <label className="block text-xs font-medium text-ink">{t("ui_new.logging.level")}
                            <select className={selectClassName} value={level}
                                    onChange={(event) => setLevel(Number.parseInt(event.target.value, 10))}>
                                {LEVELS.map((value) => <option key={value} value={value}>{t(`ui_new.logging.level_${value}`)}</option>)}
                            </select>
                        </label>
                    </>}

                    {raise.isError && <p className="text-sm text-alarm-text" role="alert">{t("ui_new.logging.failed")}</p>}
                    {done && <p className="text-sm text-ok-ink" role="status">{t("ui_new.logging.done")}</p>}
                    <PrimaryButton status="success" filled
                                   disabled={raise.isPending || (target === "core" && minutes <= 0)}
                                   onClick={activate}>
                        {t("ui_new.logging.activate")}
                    </PrimaryButton>
                </div>
            </PageBox>
        </div>
    </PageComponent>;
};

export const LoggingPage = () => <LoggingPageContent/>;
