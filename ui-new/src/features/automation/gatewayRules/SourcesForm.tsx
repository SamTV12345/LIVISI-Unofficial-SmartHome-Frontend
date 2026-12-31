import {useState} from "react";
import {useTranslation} from "react-i18next";
import {ModernSection} from "@/components/ui/ModernSurface";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import type {Sources} from "@/features/automation/gatewayRules/gatewayRules";
import {refreshRules} from "@/features/automation/gatewayRules/useGatewayRules";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {toast} from "@/lib/useToast";

export const SourcesForm = ({sources, problems}: {sources: Sources, problems: string[]}) => {
    const {t} = useTranslation();
    const [draft, setDraft] = useState(sources);
    const save = apiQueryClient.useMutation("put", "/rules/sources", {
        meta: {failed: t("ui_new.gateway_rules.sources_save_failed")},
        onSuccess: async () => {
            await refreshRules();
            toast({title: t("ui_new.gateway_rules.sources_saved")});
        }
    });
    const field = (key: "calendar" | "price_zone", hint: string) => <label className="block space-y-1">
        <span className="font-medium">{t(`ui_new.gateway_rules.${key}`)}</span>
        <Input autoCapitalize="none" spellCheck={false} type={key === "calendar" ? "url" : "text"} value={draft[key]} onChange={({target}) => setDraft({...draft, [key]: target.value.trim()})}/>
        <span className="block text-sm text-ink-soft">{hint}</span>
    </label>;
    return <ModernSection title={t("ui_new.gateway_rules.sources")}>
        <form className="space-y-4" onSubmit={(event) => {
            event.preventDefault();
            save.mutate({body: draft});
        }}>
            {problems.map((problem) => <Notice key={problem} tone="warn">{problem}</Notice>)}
            {field("calendar", t("ui_new.gateway_rules.calendar_address_hint"))}
            {field("price_zone", t("ui_new.gateway_rules.price_zone_hint"))}
            <PrimaryButton type="submit" disabled={save.isPending}>{t("ui_new.common.save")}</PrimaryButton>
            <p className="text-sm text-ink-soft">{t("ui_new.gateway_rules.credits")}</p>
        </form>
    </ModernSection>;
};
