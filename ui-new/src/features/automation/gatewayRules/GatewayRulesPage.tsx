import {Suspense, useState} from "react";
import {Pencil, Plus} from "lucide-react";
import {useTranslation} from "react-i18next";
import {useAllThings} from "@/app/allThings";
import {PageSkeleton} from "@/app/layout/PageSkeleton";
import {ModernSection} from "@/components/ui/ModernSurface";
import {PageComponent} from "@/components/ui/PageComponent";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Switch} from "@/components/ui/Switch";
import {GatewayRuleForm} from "@/features/automation/gatewayRules/GatewayRuleForm";
import {newRule, secretOf, type GatewayRule, type GatewayRuleState} from "@/features/automation/gatewayRules/gatewayRules";
import {SourcesForm} from "@/features/automation/gatewayRules/SourcesForm";
import {refreshRules, useGatewayRules} from "@/features/automation/gatewayRules/useGatewayRules";
import {apiQueryClient} from "@/lib/api/openapiClient";

const RuleRow = ({state: {rule, holds, actedAt, error}, onEdit}: {state: GatewayRuleState, onEdit: () => void}) => {
    const {t, i18n} = useTranslation();
    const save = apiQueryClient.useMutation("put", "/rules/{id}", {meta: {failed: t("ui_new.gateway_rules.save_failed")}, onSuccess: refreshRules});
    const now = holds === null || holds === undefined ? "unknown" : holds ? "holds" : "holds_not";
    const facts = [
        t(`ui_new.gateway_rules.kind_${rule.trigger.kind}`),
        rule.enabled && rule.trigger.kind !== "webhook" && t(`ui_new.gateway_rules.${now}`),
        actedAt && t("ui_new.gateway_rules.acted", {time: new Date(actedAt).toLocaleString(i18n.language, {dateStyle: "short", timeStyle: "short"}), interpolation: {escapeValue: false}})
    ];
    return <div className="flex min-h-17 items-center gap-2 py-2">
        <span className="min-w-0 flex-1">
            <span className="block font-semibold wrap-break-word">{rule.name}</span>
            <span className="block text-sm text-ink-soft">{facts.filter(Boolean).join(", ")}</span>
            {error && <span className="block text-sm wrap-break-word text-alarm-text">{t("ui_new.gateway_rules.error", {error, interpolation: {escapeValue: false}})}</span>}
        </span>
        <button type="button" aria-label={t("ui_new.gateway_rules.edit", {name: rule.name})} onClick={onEdit}
                className="grid size-11 shrink-0 place-items-center rounded-xl text-ink-soft hover:bg-surface-soft"><Pencil size={18} aria-hidden/></button>
        <Switch label={rule.name} checked={rule.enabled} disabled={save.isPending} onChange={(enabled) => save.mutate({params: {path: {id: rule.id}}, body: {...rule, enabled}})}/>
    </div>;
};

const Content = () => {
    const {t} = useTranslation();
    const {rules, sources, problems} = useGatewayRules();
    const {interactions} = useAllThings();
    // Which devices can be switched or heated is the same for every bridge.
    const {data: {devices}} = apiQueryClient.useSuspenseQuery("get", "/exposure/{protocol}", {params: {path: {protocol: "homekit"}}});
    const [edited, setEdited] = useState<GatewayRule>();
    const isNew = edited !== undefined && rules.every(({rule}) => rule.id !== edited.id);
    const form = edited && <GatewayRuleForm
        key={`${edited.id} ${secretOf(edited) ?? ""}`}
        rule={edited}
        isNew={isNew}
        hasCalendar={sources.calendar !== ""}
        devices={devices}
        scenarios={interactions ?? []}
        onAddress={setEdited}
        onDone={() => setEdited(undefined)}
    />;
    return <PageComponent title={t("ui_new.gateway_rules.title")} subtitle={t("ui_new.gateway_rules.subtitle")} to="/automation">
        <div className="space-y-5">
            <ModernSection title={t("ui_new.gateway_rules.title")}>
                {rules.length === 0 && !isNew && <p className="mb-3 text-ink-soft">{t("ui_new.gateway_rules.none")}</p>}
                <ul className="divide-y">
                    {rules.map((state) => <li key={state.rule.id}>
                        {state.rule.id === edited?.id ? <div className="py-4">{form}</div> : <RuleRow state={state} onEdit={() => setEdited(state.rule)}/>}
                    </li>)}
                </ul>
                {isNew ? <div className="pt-4">{form}</div> : <PrimaryButton className="mt-3" onClick={() => setEdited(newRule())}>
                    <Plus size={18} aria-hidden/>{t("ui_new.gateway_rules.add")}
                </PrimaryButton>}
            </ModernSection>
            <SourcesForm sources={sources} problems={problems}/>
        </div>
    </PageComponent>;
};

export const GatewayRulesPage = () => <Suspense fallback={<PageSkeleton cards={2}/>}><Content/></Suspense>;
