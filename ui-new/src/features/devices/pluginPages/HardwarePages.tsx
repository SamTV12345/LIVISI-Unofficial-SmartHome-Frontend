import {useEffect, useEffectEvent, useRef, useState} from "react";
import {Volume2} from "lucide-react";
import {useNavigate} from "react-router-dom";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {useAllThings} from "@/app/allThings";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import type {SocketMessage} from "@/models/SocketMessage";
import {GoOnWithout, NextButton, PageCard, SaveFailed, useTask, Working} from "@/features/devices/pluginPages/parts";
import {usePluginAction} from "@/features/devices/pluginPages/pluginAction";
import type {PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import {type FullCapability, useCapabilities, useConfigureCapability} from "@/features/devices/pluginPages/useCapabilities";
import {RichText} from "@/features/devices/wizard/richText";

const COSIP = "CosipDevices.RWE";
const SIREN_MS = 3_000;
/** How long the actuator gets to say that it is ready; the original app goes on after that as well. */
const READY_AFTER_MS = 30_000;
const SAVED_AFTER_MS = 10_000;
/** A shorter way up or down is a failed measurement. */
const SHORTEST_WAY_S = 5;

/** The optional test of the siren: loud, for three seconds. */
export const SirenTestPage = ({form: {texts}, deviceId, onNext}: PluginPageProps) => {
    const send = usePluginAction();
    const siren = useCapabilities(deviceId)?.find((capability) => capability.type === "SirenActuator");
    const {working, failed, run} = useTask();

    if (!siren) {
        return <Working/>;
    }
    return <PageCard>
        <RichText html={texts.SirPage2PostIncludeTag}/>
        <PrimaryButton disabled={working} onClick={() => void run(async () => {
            const answer = await send({
                type: "ActivateSiren", target: "/capability/" + siren.id, namespace: COSIP, params: {channel: "Alarm", offTimer: SIREN_MS}
            });
            await new Promise((resolve) => setTimeout(resolve, SIREN_MS));
            return answer.resultCode !== "UnexpectedFailure";
        })}>
            <Volume2 size={20} aria-hidden/>{texts.PlaySoundButtonTag}
        </PrimaryButton>
        {failed && <SaveFailed/>}
        <NextButton onClick={() => onNext()}/>
    </PageCard>;
};

const eventName = (message: SocketMessage) => message.type.split("/").pop();
const isFrom = (message: SocketMessage, id: string) => message.source.split("/").pop() === id;

/** The seconds the shutter took; the actuator counts in tenths. */
export const measuredSeconds = (message: SocketMessage, capabilityId: string, step: string): number | undefined => {
    if (eventName(message) !== "RollerShutterCalibrated" || !isFrom(message, capabilityId) || message.properties?.calibrationStep !== step) {
        return undefined;
    }
    const tenths = Number.parseInt(String(message.properties?.value), 10);
    return Number.isNaN(tenths) ? 0 : Math.round(tenths / 10);
};

type CalibrationStep = "intro" | "starting" | "raise" | "lower" | "raiseAgain" | "done";

const Calibration = ({texts, capability, onNext, onFinish}: {texts: Record<string, string>, capability: FullCapability, onNext: () => void, onFinish: () => void}) => {
    const send = usePluginAction();
    const configure = useConfigureCapability();
    const {working, failed, run} = useTask();
    const [step, setStep] = useState<CalibrationStep>("intro");
    const [unsuccessful, setUnsuccessful] = useState(false);
    const [down, setDown] = useState<number | undefined>(undefined);
    const [up, setUp] = useState<number | undefined>(undefined);
    const saved = useRef<(() => void) | undefined>(undefined);

    const listen = useEffectEvent((message: SocketMessage) => {
        if (step === "starting" && eventName(message) === "RollerShutterCalibrated" && isFrom(message, capability.id)
            && message.properties?.calibrationStep === "Initialized") {
            setStep("raise");
        }
        if (step === "lower") {
            setDown(measuredSeconds(message, capability.id, "MeasuredFullDown") ?? down);
        }
        if (step === "raiseAgain") {
            setUp(measuredSeconds(message, capability.id, "MeasuredFullUp") ?? up);
        }
        const changed = eventName(message) === "ConfigurationChanged" ? (message.data as {capabilities?: {id?: string}[]} | undefined)?.capabilities : undefined;
        if (Array.isArray(changed) && changed.some(({id}) => id === capability.id)) {
            saved.current?.();
        }
    });
    useEffect(() => subscribeToSocketMessages((message) => listen(message)), []);
    useEffect(() => {
        if (step !== "starting") {
            return;
        }
        const timer = setTimeout(() => setStep("raise"), READY_AFTER_MS);
        return () => clearTimeout(timer);
    }, [step]);

    const calibrate = (type: "StartCalibration" | "StopCalibration") =>
        send({type, target: "/capability/" + capability.id, namespace: COSIP});

    const start = () => {
        setDown(undefined);
        setUp(undefined);
        setStep("starting");
        void run(async () => {
            try {
                await calibrate("StartCalibration");
            } catch {
                setStep("intro");
                return false;
            }
        });
    };
    const finish = () => void run(async () => {
        const taken = new Promise<void>((resolve) => {
            saved.current = resolve;
            setTimeout(resolve, SAVED_AFTER_MS);
        });
        await configure(capability.id, {timeFullUp: 10 * (up ?? 0), timeFullDown: 10 * (down ?? 0)});
        await taken;
        await calibrate("StopCalibration");
        onNext();
    });

    if (step === "starting") {
        return <Working/>;
    }
    if (step === "raise") {
        return <PageCard title={texts.Raise}>
            <p>{texts.RaiseCompletely}</p>
            <NextButton onClick={() => setStep("lower")}/>
        </PageCard>;
    }
    if (step === "lower") {
        return <PageCard title={texts.Lower}>
            <p>{texts.LowerCompletely}</p>
            {down !== undefined && <Notice tone="ok">{down} {texts.SecondsTag}</Notice>}
            <NextButton disabled={down === undefined} onClick={() => setStep("raiseAgain")}/>
        </PageCard>;
    }
    if (step === "raiseAgain") {
        return <PageCard title={texts.RaiseAgain}>
            <p>{texts.RaiseCompletely}</p>
            {up !== undefined && <Notice tone="ok">{up} {texts.SecondsTag}</Notice>}
            <NextButton disabled={up === undefined} onClick={() => {
                const tooShort = (down ?? 0) < SHORTEST_WAY_S || (up ?? 0) < SHORTEST_WAY_S;
                setUnsuccessful(tooShort);
                setStep(tooShort ? "intro" : "done");
            }}/>
        </PageCard>;
    }
    if (step === "done") {
        return working ? <Working>{texts.FinishingCalibration}</Working> : <PageCard title={texts.Done}>
            <p>{up} {texts.SecondsTag} {texts.RaiseTime}</p>
            <p>{down} {texts.SecondsTag} {texts.LowerTime}</p>
            {failed && <SaveFailed/>}
            <NextButton onClick={finish}/>
        </PageCard>;
    }
    return <PageCard title={[texts.Calibration, unsuccessful && texts.Unsuccessful].filter(Boolean).join(" ")}>
        <p>{texts.CalibrationIntro}</p>
        {failed && <SaveFailed/>}
        <PrimaryButton filled onClick={start}>{unsuccessful ? texts.RepeatCalibration : texts.StartCalibration}</PrimaryButton>
        <PrimaryButton onClick={onFinish}>{texts.SkipCalibration}</PrimaryButton>
    </PageCard>;
};

/** Measures how long the shutter takes up and down, while the user holds the buttons at the wall. */
export const ShutterCalibrationPage = ({form: {texts}, deviceId, onNext, onFinish}: PluginPageProps) => {
    const actuator = useCapabilities(deviceId)?.find((capability) => capability.type === "RollerShutterActuator");
    return actuator ? <Calibration texts={texts} capability={actuator} onNext={() => onNext()} onFinish={onFinish}/> : <Working/>;
};

/** Whether the feed-in of the solar system is limited already; if so, the limit is not asked for. */
export const FeedInLimitQuestionPage = ({form: {texts}, onNext}: PluginPageProps) => <PageCard>
    <p>{texts.NPercentRuleQuestion}</p>
    <PrimaryButton filled onClick={() => onNext(2)}>{texts.YesTag}</PrimaryButton>
    <PrimaryButton onClick={() => onNext()}>{texts.NoTag}</PrimaryButton>
</PageCard>;

/** How much of its power the inverter may feed in. It cannot be changed later. */
export const FeedInLimitPage = ({form: {texts}, onNext}: PluginPageProps) => {
    const send = usePluginAction();
    const devices = useAllThings().devices ?? {};
    const {working, failed, run} = useTask();
    const [percent, setPercent] = useState("");
    // The meter has no limit of its own: it belongs to the inverter, whichever of the two is being added.
    const control = Object.values(devices).find((device) => device.product === "EnergyDevices.SMA" && device.type === "Inverter")
        ?.capabilityData?.find((capability) => capability.type === "GenerationControl")?.id;
    const valid = /^\d{1,3}$/.test(percent) && Number(percent) <= 100;

    if (working) {
        return <Working/>;
    }
    return <PageCard title={texts.NLimitationRuleTitle}>
        <p>{texts.NLimitationRuleExplanation1}</p>
        <p className="font-semibold">{texts.NLimitationRuleExplanation2}</p>
        <form className="space-y-4" onSubmit={(event) => {
            event.preventDefault();
            void run(async () => {
                if (!control) {
                    return false;
                }
                await send({type: "SetGenerationLimit", target: "/capability/" + control, namespace: "EnergyDevices.SMA", params: {limitPercent: Number(percent)}});
                onNext();
            });
        }}>
            <label className="block text-sm font-medium text-ink">
                {texts.SetFeedInPercentageTitle} ({texts.FeedInPercentageTag})
                <Input className="mt-2" inputMode="numeric" value={percent} maxLength={3} onChange={(event) => setPercent(event.target.value.replace(/\D/g, ""))}/>
            </label>
            {failed && <SaveFailed/>}
            <NextButton disabled={!valid}/>
        </form>
        {failed && <GoOnWithout onNext={onNext}/>}
    </PageCard>;
};

/** Offers the scenario for the heating; scenarios are made on their own page. */
export const ScenarioOfferPage = ({form: {texts}, onNext}: PluginPageProps) => {
    const navigate = useNavigate();
    return <PageCard title={texts.InstallEcoOverwriteTitleTag}>
        <p>{texts.InstallEcoOverwriteBodyTag}</p>
        <PrimaryButton filled onClick={() => navigate("/automation")}>{texts.InstallEcoOverwriteCreateButtonTag}</PrimaryButton>
        <PrimaryButton onClick={() => onNext()}>{texts.InstallEcoOverwriteSkipButtonTag}</PrimaryButton>
    </PageCard>;
};
