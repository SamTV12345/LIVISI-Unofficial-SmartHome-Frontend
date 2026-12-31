import {useState} from "react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {ActionList} from "@/features/automation/gatewayRules/ActionList";
import {secretOf, type Candidate, type GatewayRule} from "@/features/automation/gatewayRules/gatewayRules";
import {TriggerFields} from "@/features/automation/gatewayRules/TriggerFields";
import {refreshRules} from "@/features/automation/gatewayRules/useGatewayRules";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {toast} from "@/lib/useToast";
import type {Interaction} from "@/models/Interaction";

type Props = {
    rule: GatewayRule,
    isNew: boolean,
    hasCalendar: boolean,
    devices: Candidate[],
    scenarios: Interaction[],
    /** A webhook got its address. */
    onAddress: (rule: GatewayRule) => void,
    onDone: () => void
};

export const GatewayRuleForm = ({rule, isNew, hasCalendar, devices, scenarios, onAddress, onDone}: Props) => {
    const {t} = useTranslation();
    const [draft, setDraft] = useState(rule);
    const change = (changes: Partial<GatewayRule>) => setDraft((before) => ({...before, ...changes}));
    const params = {path: {id: rule.id}};
    const save = apiQueryClient.useMutation("put", "/rules/{id}", {
        meta: {failed: t("ui_new.gateway_rules.save_failed")},
        onSuccess: async (saved) => {
            await refreshRules();
            // The address of a new webhook is what one came for.
            const isNewAddress = saved.trigger.kind === "webhook" && secretOf(saved) !== secretOf(draft);
            if (isNewAddress) onAddress(saved);
            else onDone();
        }
    });
    const remove = apiQueryClient.useMutation("delete", "/rules/{id}", {
        meta: {failed: t("ui_new.gateway_rules.remove_failed")},
        onSuccess: async () => {
            await refreshRules();
            onDone();
        }
    });
    const run = apiQueryClient.useMutation("post", "/rules/{id}/run", {
        meta: {failed: t("ui_new.gateway_rules.run_failed")},
        onSuccess: () => {
            toast({title: t("ui_new.gateway_rules.run_done")});
        },
        onSettled: refreshRules
    });
    const choices = {devices, scenarios};

    return <form className="space-y-6" onSubmit={(event) => {
        event.preventDefault();
        save.mutate({params, body: draft});
    }}>
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.gateway_rules.name")}
            <Input required maxLength={64} value={draft.name} onChange={({target}) => change({name: target.value})}/>
        </label>
        <TriggerFields trigger={draft.trigger} hasCalendar={hasCalendar} onChange={(trigger) => change({trigger})}/>
        <ActionList {...choices} title={t("ui_new.gateway_rules.then")} actions={draft.actions} onChange={(actions) => change({actions})}/>
        {draft.trigger.kind !== "webhook" && <ActionList
            {...choices}
            title={t("ui_new.gateway_rules.afterwards")}
            hint={t("ui_new.gateway_rules.afterwards_hint")}
            actions={draft.afterwards}
            onChange={(afterwards) => change({afterwards})}
        />}
        <div className="flex flex-col gap-2 sm:flex-row">
            <PrimaryButton type="submit" filled disabled={save.isPending || draft.actions.length === 0}>{t("ui_new.common.save")}</PrimaryButton>
            <PrimaryButton status="warning" onClick={onDone}>{t("ui_new.common.close")}</PrimaryButton>
        </div>
        {!isNew && <div className="space-y-2 border-t border-line pt-4">
            {/* It runs as it was saved. */}
            <PrimaryButton disabled={run.isPending || draft !== rule} onClick={() => run.mutate({params})}>{t("ui_new.gateway_rules.run")}</PrimaryButton>
            <ConfirmButton warning={t("ui_new.gateway_rules.remove_confirm")} disabled={remove.isPending} onConfirm={() => remove.mutate({params})}>{t("ui_new.gateway_rules.remove")}</ConfirmButton>
        </div>}
    </form>;
};
