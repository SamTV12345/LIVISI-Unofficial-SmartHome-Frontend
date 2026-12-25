import {useActionState, useState} from "react";
import {useNavigate} from "react-router-dom";
import {useTranslation} from "react-i18next";
import {SubmitButton} from "@/components/ui/SubmitButton";
import {FIELD, Input} from "@/components/ui/TextInput";
import {apiQueryClient} from "@/lib/api/openapiClient";
import {invalidateAllThings, useAllThings} from "@/app/allThings";
import {buildCapabilityCatalog} from "@/features/automation/capabilityCatalog";
import {buildNewInteraction, isScenarioNameValid} from "@/features/automation/newScenario";
import {climateRooms, roomsForWindowReduction} from "@/features/automation/roomPlans";
import {buildInteractionRulesFromDrafts} from "@/features/automation/ruleDraftBuilding";
import {createRuleDraftsFromInteraction} from "@/features/automation/ruleDraftParsing";
import {newRuleMessage} from "@/features/automation/ruleMessages";
import {useReceivers} from "@/features/automation/RuleMessageEditor";
import {prepareMessages, storeMessages} from "@/features/automation/useScenarioMessages";
import {newPlan} from "@/features/automation/plans";
import {isTemplateAvailable, ROOM_TEMPLATES, SCENARIO_TEMPLATES, type ScenarioTemplate} from "@/features/automation/scenarioTemplates";
import {cn} from "@/lib/utils";

type FailedDraft = {name: string, template: ScenarioTemplate};

const SELECT = cn(FIELD, "text-base");

/** Creates a switched-off scenario and opens it for editing. */
export const NewScenario = () => {
    const {t} = useTranslation();
    const navigate = useNavigate();
    const things = useAllThings();
    const catalog = buildCapabilityCatalog(things);
    const [template, setTemplate] = useState<ScenarioTemplate>("blank");
    const climates = climateRooms(things);
    const roomsFor = (id: ScenarioTemplate) => id === "windowReduction" ? roomsForWindowReduction(climates, things.interactions) : climates;
    const available = (id: ScenarioTemplate) => isTemplateAvailable(id, catalog) && (!ROOM_TEMPLATES.includes(id) || roomsFor(id).length > 0)
        && ((id !== "presence" && id !== "mould") || newPlan(id, things) !== undefined);
    const receivers = useReceivers();
    const create = apiQueryClient.useMutation("post", "/interaction", {meta: {failed: t("ui_new.automation.new_failed")}});

    // The state is what was typed when it failed, so that nobody has to type it again.
    const [failed, submit] = useActionState<FailedDraft | undefined, FormData>(async (_previous, form) => {
        const draft = {name: String(form.get("name")), template};
        const room = climates.find((entry) => entry.id === form.get("room"));
        if (!isScenarioNameValid(draft.name)) return undefined;
        try {
            const body = buildNewInteraction(draft.name, catalog, new Date(), template, room, things);
            // An alarm should reach whoever is not at home, if there is a way.
            const alarm = template === "alarm" && (receivers.push || receivers.sms)
                ? await prepareMessages(createRuleDraftsFromInteraction(body).map((rule, index) => index === 0
                    ? {...rule, message: {...newRuleMessage(receivers.push ? {push: true, sms: false} : {push: false, sms: true}), text: t("ui_new.automation.alarm_message")}}
                    : rule), body.id)
                : undefined;
            const created = await create.mutateAsync({body: alarm ? {...body, rules: buildInteractionRulesFromDrafts(alarm, catalog)} : body});
            void invalidateAllThings();
            const id = (created as {id?: string} | undefined)?.id;
            if (id && alarm) await storeMessages(alarm, id, draft.name);
            if (id) void navigate(`/automation/${id}`);
            return undefined;
        } catch {
            return draft;
        }
    }, undefined);

    return <form key={failed && `${failed.name}|${failed.template}`} action={submit} className="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-end">
        <label className="flex min-w-0 flex-1 flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.automation.new_name")}
            <Input name="name" defaultValue={failed?.name} required pattern=".*\S.*"/>
        </label>
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.automation.template_label")}
            <select value={template} onChange={(event) => setTemplate(event.target.value as ScenarioTemplate)} className={SELECT}>
                {SCENARIO_TEMPLATES.filter(available).map((id) => (
                    <option key={id} value={id}>{t(`ui_new.automation.template_${id}`)}</option>
                ))}
            </select>
        </label>
        {ROOM_TEMPLATES.includes(template) && <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.device_detail.room")}
            <select key={template} name="room" className={SELECT}>
                {roomsFor(template).map((room) => <option key={room.id} value={room.id}>{room.name}</option>)}
            </select>
        </label>}
        <SubmitButton className="sm:w-auto">{t("ui_new.automation.new_create")}</SubmitButton>
    </form>;
};
