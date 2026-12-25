import {type FormEvent, useEffect, useEffectEvent, useState} from "react";
import {Notice} from "@/components/ui/Notice";
import {Input} from "@/components/ui/TextInput";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {subscribeToSocketMessages} from "@/app/realtime/socketMessages";
import {inclusionOutcome} from "@/features/devices/discovery/discoveryEvents";
import {NextButton, PageCard, useTask, Working} from "@/features/devices/pluginPages/parts";
import {propertyOf, usePluginAction} from "@/features/devices/pluginPages/pluginAction";
import type {EncryptionKeyForm, PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import {useCapabilities, useConfigureCapability} from "@/features/devices/pluginPages/useCapabilities";

const LOCK = "ENTR.Yale";

/** `ABC-123`, whatever was typed between the characters. */
export const formatPin = (typed: string): string => {
    const plain = typed.replace(/[^0-9a-z]/gi, "").toUpperCase().slice(0, 6);
    return plain.length > 3 ? `${plain.slice(0, 3)}-${plain.slice(3)}` : plain;
};

type CodeFieldProps = {
    title?: string,
    hint: string[],
    label: string,
    value: string,
    placeholder?: string,
    secret?: boolean,
    maxLength: number,
    valid: boolean,
    error?: string,
    onChange: (value: string) => void,
    onSubmit: () => void
};

const CodeField = ({title, hint, label, value, placeholder, secret, maxLength, valid, error, onChange, onSubmit}: CodeFieldProps) => {
    const submit = (event: FormEvent) => {
        event.preventDefault();
        onSubmit();
    };
    return <PageCard title={title}>
        <form className="space-y-4" onSubmit={submit}>
            {hint.map((line) => <p key={line}>{line}</p>)}
            <Input aria-label={label} type={secret ? "password" : "text"} autoComplete="off" value={value} placeholder={placeholder} maxLength={maxLength} onChange={(event) => onChange(event.target.value)}/>
            {error && <Notice tone="alarm">{error}</Notice>}
            <NextButton disabled={!valid}/>
        </form>
    </PageCard>;
};

/** The PIN on the sticker of a Bluetooth device; the controller checks it while it includes the device. */
export const DevicePinPage = ({form: {texts}, refused, onChange, onNext}: PluginPageProps) => {
    const [pin, setPin] = useState("");
    return <CodeField
        title={texts.InclusionPINValidationTitleTag}
        hint={[texts.InclusionPINValidationDescriptionTag]}
        label={texts.InclusionPINValidationTitleTag}
        value={pin}
        placeholder="XXX-XXX"
        maxLength={7}
        valid={/^[0-9A-Z]{3}-[0-9]{3}$/.test(pin)}
        error={refused ? texts.InclusionPINErrorMessageTag : undefined}
        onChange={(value) => setPin(formatPin(value))}
        onSubmit={() => {
            onChange({volatile: {pin: pin.replace("-", "")}});
            onNext();
        }}
    />;
};

/** The key an energy meter encrypts its radio messages with. */
export const EncryptionKeyPage = ({form: {texts, usage}, refused, onChange, onNext}: PluginPageProps<EncryptionKeyForm>) => {
    const [key, setKey] = useState("");
    return <CodeField
        hint={[texts.SerialNumberTag, texts.SerialNumberTag2]}
        label={texts.SerialNumberTag}
        value={key}
        maxLength={16}
        valid={/^[0-9a-z]{16}$/i.test(key)}
        error={refused ? texts.IncorrectCodeTag : undefined}
        onChange={(value) => setKey(value.replace(/[^0-9a-z]/gi, ""))}
        onSubmit={() => {
            onChange({volatile: {MBusEncryptionKey: key}, tags: {units: "kWh", usage}});
            onNext();
        }}
    />;
};

/** The key code of the door lock's own app; the lock confirms it through a changed configuration. */
export const LockCodePage = ({form: {texts}, deviceId, onNext}: PluginPageProps) => {
    const send = usePluginAction();
    const {working, failed, run} = useTask({ownText: true});
    const [code, setCode] = useState("");
    const [sent, setSent] = useState(false);

    const confirmed = useEffectEvent(() => onNext());
    useEffect(() => {
        if (!sent) {
            return;
        }
        return subscribeToSocketMessages((message) => {
            if (inclusionOutcome(message, deviceId) === "included") {
                confirmed();
            }
        });
    }, [sent, deviceId]);

    const verify = () => {
        setSent(true);
        void run(async () => {
            const answer = await send({type: "VerifyPairingCode", target: "/device/" + deviceId, namespace: LOCK, params: {pairingCode: code}});
            const accepted = propertyOf(answer, "error") !== "InvalidPairingCode" && answer.resultCode !== "UnexpectedFailure";
            setSent(accepted);
            return accepted;
        });
    };

    if (working || sent) {
        return <Working/>;
    }
    return <div className="space-y-4">
        <CodeField
            title={texts.InclusionPUCValidationTitleTag}
            hint={[texts.InclusionPUCValidationDescriptionTag]}
            label={texts.InclusionPUCPlaceholderTag}
            placeholder={texts.InclusionPUCPlaceholderTag}
            value={code}
            secret
            maxLength={6}
            valid={/^[0-9a-z]{6}$/i.test(code)}
            error={failed ? texts.InclusionPUCErrorMessageTag : undefined}
            onChange={setCode}
            onSubmit={verify}
        />
        {failed && <PageCard>
            <p>{texts.InclusionPUCErrorInformationPart3Tag}</p>
            <PrimaryButton onClick={() => onNext()}>{texts.InclusionPUCErrorInformationPart2Tag}</PrimaryButton>
        </PageCard>}
    </div>;
};

/** Whether the door lock may only be opened from the app with a PIN, and which one. */
export const LockPinPage = ({form: {texts}, deviceId, onNext, onFinish}: PluginPageProps) => {
    const send = usePluginAction();
    const configure = useConfigureCapability();
    const lock = useCapabilities(deviceId)?.find((capability) => capability.type === "DoorLock");
    const {working, failed, run} = useTask({ownText: true});
    const [step, setStep] = useState<"question" | "skipping" | "pin">("question");
    const [pin, setPin] = useState("");

    if (!lock || working) {
        return <Working/>;
    }
    if (step === "pin") {
        return <CodeField
            title={texts.InclusionPINValidationTitleTag}
            hint={[texts.InclusionPINLabelTag]}
            label={texts.InclusionPINValidationTitleTag}
            value={pin}
            secret
            maxLength={4}
            valid={/^[0-9]{4}$/.test(pin)}
            error={failed ? texts.InclusionPINErrorMessageTag : undefined}
            onChange={(value) => setPin(value.replace(/\D/g, ""))}
            onSubmit={() => void run(async () => {
                const answer = await send({type: "ChangePin", target: "/capability/" + lock.id, namespace: LOCK, params: {newPin: pin}});
                if (answer.resultCode === "UnexpectedFailure") {
                    return false;
                }
                onNext();
            })}
        />;
    }
    if (step === "skipping") {
        return <PageCard title={texts.InclusionSetupPINModalTitleTag}>
            <p>{texts.InclusionSetupPINModalMessageTag}</p>
            {failed && <Notice tone="alarm">{texts.InclusionPINErrorMessageTag}</Notice>}
            <PrimaryButton filled onClick={() => setStep("pin")}>{texts.InclusionSetupPINModalCancelButtonTag}</PrimaryButton>
            <PrimaryButton onClick={() => void run(async () => {
                await configure(lock.id, {hasPin: false});
                onFinish();
            })}>{texts.InclusionSetupPINModalOKButtonTag}</PrimaryButton>
        </PageCard>;
    }
    return <PageCard title={texts.InclusionSetupPinTitleTag}>
        <p>{texts.InclusionSetupPinDescriptionTag}</p>
        <PrimaryButton filled onClick={() => setStep("pin")}>{texts.InclusionSetupPinButtonTag}</PrimaryButton>
        <PrimaryButton onClick={() => setStep("skipping")}>{texts.InclusionSkipSetupPinButtonTag}</PrimaryButton>
    </PageCard>;
};
