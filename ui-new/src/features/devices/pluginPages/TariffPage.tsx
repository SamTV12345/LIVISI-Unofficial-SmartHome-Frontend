import {type FormEvent, useEffect, useEffectEvent, useState} from "react";
import {useTranslation} from "react-i18next";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {GoOnWithout, NextButton, PageCard, useTask, Working} from "@/features/devices/pluginPages/parts";
import {succeeded, toProduct, usePluginAction} from "@/features/devices/pluginPages/pluginAction";
import type {PluginPageProps, TariffForm} from "@/features/devices/pluginPages/pluginForm";
import {currentTariff, dayOf, isPriceInput, parsePrice, startOf, type StoredTariff, storedPrice, tariffParams} from "@/features/devices/pluginPages/tariff";
import {useCapabilities} from "@/features/devices/pluginPages/useCapabilities";

const DAY_MS = 24 * 60 * 60_000;

type EditorProps = PluginPageProps<TariffForm> & {capabilityId: string, stored: StoredTariff | undefined};

const TariffEditor = ({form: {texts, title, info, tariff: spec}, capabilityId, stored, onNext}: EditorProps) => {
    const {t} = useTranslation();
    const send = usePluginAction();
    const {working, failed, run} = useTask({ownText: true});
    const [asked, setAsked] = useState(spec.question === undefined);
    const [highLow, setHighLow] = useState(false);
    // A tariff that already runs can only be replaced from tomorrow on.
    const [firstDay] = useState(() => dayOf(new Date(Date.now() + (stored && !spec.onlyOnce ? DAY_MS : 0))));
    const [day, setDay] = useState(firstDay);
    const [prices, setPrices] = useState<Record<string, string>>(() => Object.fromEntries(
        [...spec.fields, ...spec.highLow?.fields ?? []].map((field) => [field.param, storedPrice(stored, field)])));
    const fields = highLow && spec.highLow ? spec.highLow.fields : spec.fields;
    const complete = day !== "" && fields.every((field) => parsePrice(prices[field.param]) !== undefined);

    const store = (values: Record<string, number | boolean>, start: string) => run(async () => {
        const address = spec.product ? toProduct(spec.product) : {target: "/capability/" + capabilityId, namespace: spec.namespace ?? ""};
        const answer = await send({type: spec.action, ...address, params: tariffParams(spec, capabilityId, start, values)});
        if (!succeeded(answer)) {
            return false;
        }
        onNext();
    });
    const submit = (event: FormEvent) => {
        event.preventDefault();
        const entered = Object.fromEntries(fields.map((field) => [field.param, parsePrice(prices[field.param]) ?? 0]));
        void store({...spec.constants, ...entered}, startOf(day, spec, new Date()));
    };
    const decline = () => void store(spec.declined ?? {}, new Date().toISOString());

    if (working) {
        return <Working/>;
    }
    const failure = failed && <>
        <Notice tone="alarm">{texts.ErrorTitle ?? t("ui_new.plugin_page.refused")}{texts.SaveErrorMessage && <><br/>{texts.SaveErrorMessage}</>}</Notice>
        <GoOnWithout onNext={onNext}/>
    </>;
    if (!asked && spec.question) {
        return <PageCard>
            <p>{texts[spec.question]}</p>
            {failure}
            <PrimaryButton filled onClick={() => setAsked(true)}>{texts[spec.yes ?? ""]}</PrimaryButton>
            {spec.other && <PrimaryButton filled onClick={() => {
                setHighLow(true);
                setAsked(true);
            }}>{texts[spec.other]}</PrimaryButton>}
            {spec.no && <PrimaryButton onClick={decline}>{texts[spec.no]}</PrimaryButton>}
        </PageCard>;
    }
    return <PageCard title={texts[highLow && spec.highLow ? spec.highLow.title : title]}>
        <p>{texts[info]}</p>
        <form className="space-y-4" onSubmit={submit}>
            {!spec.onlyOnce && <label className="block text-sm font-medium text-ink">
                {texts.StartDateTag}
                <Input className="mt-2" type="date" min={firstDay} value={day} onChange={(event) => setDay(event.target.value)}/>
            </label>}
            {fields.map((field) => <label key={field.param} className="block text-sm font-medium text-ink">
                {texts[field.label]} ({t(`ui_new.plugin_page.per_${field.unit}`)})
                <Input
                    className="mt-2"
                    inputMode="decimal"
                    value={prices[field.param]}
                    onChange={(event) => {
                        const value = event.target.value;
                        if (isPriceInput(value, field.unit)) {
                            setPrices((current) => ({...current, [field.param]: value}));
                        }
                    }}
                />
            </label>)}
            {failure}
            <NextButton disabled={!complete}/>
        </form>
        {!spec.question && spec.no && <PrimaryButton onClick={decline}>{texts[spec.no]}</PrimaryButton>}
    </PageCard>;
};

/** Asks for a tariff, starting with the one the controller already has. */
export const TariffPage = (props: PluginPageProps<TariffForm>) => {
    const {form: {tariff: spec}, deviceId, onNext} = props;
    const send = usePluginAction();
    const capabilityId = useCapabilities(deviceId)?.find((capability) => capability.type === spec.sensor)?.id;
    const [loaded, setLoaded] = useState<{stored: StoredTariff | undefined} | undefined>(undefined);

    const take = useEffectEvent((stored: StoredTariff | undefined) => {
        if (spec.onlyOnce && stored?.Price) {
            onNext();
        } else {
            setLoaded({stored});
        }
    });
    useEffect(() => {
        if (!capabilityId) {
            return;
        }
        let active = true;
        const address = spec.product
            ? {...toProduct(spec.product), params: {capabilityId}}
            : {target: "/capability/" + capabilityId, namespace: spec.namespace ?? ""};
        void send({type: "GetTariffs", ...address})
            .then((answer) => currentTariff(answer, new Date()), () => undefined)
            .then((stored) => {
                if (active) {
                    take(stored);
                }
            });
        return () => {
            active = false;
        };
    }, [capabilityId, spec, send]);

    return capabilityId && loaded ? <TariffEditor {...props} capabilityId={capabilityId} stored={loaded.stored}/> : <Working/>;
};
