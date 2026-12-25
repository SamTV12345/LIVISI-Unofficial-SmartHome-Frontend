import {type FormEvent, useEffect, useState} from "react";
import {Notice} from "@/components/ui/Notice";
import {Input} from "@/components/ui/TextInput";
import {NextButton, PageCard, SaveFailed, useTask, Working} from "@/features/devices/pluginPages/parts";
import {propertyOf, succeeded, toProduct, usePluginAction} from "@/features/devices/pluginPages/pluginAction";
import type {GatewayIpForm, PluginPageProps} from "@/features/devices/pluginPages/pluginForm";
import {useCapabilities, useConfigureCapability} from "@/features/devices/pluginPages/useCapabilities";

const CAMERA = "Camera.Samsung/2.0";
const HEATING = "EasyHomeControl.Buderus/2.0";

export const isIpAddress = (value: string): boolean => {
    const parts = value.trim().split(".");
    return parts.length === 4 && parts.every((part) => /^\d{1,3}$/.test(part) && Number(part) <= 255);
};

/** `AA:BB:CC:DD:EE:FF`, whatever was typed between the pairs. */
export const formatMac = (typed: string): string =>
    (typed.replace(/[^0-9a-f]/gi, "").toUpperCase().slice(0, 12).match(/.{1,2}/g) ?? []).join(":");

const onSubmitOf = (submit: () => void) => (event: FormEvent) => {
    event.preventDefault();
    submit();
};

const IpInput = ({value, label, onChange}: {value: string, label: string, onChange: (value: string) => void}) =>
    <Input aria-label={label} inputMode="decimal" autoComplete="off" placeholder="192.168.0.10" value={value} onChange={(event) => onChange(event.target.value)}/>;

/** Where the manufacturer's own gateway is; its driver on the controller checks the address. */
export const GatewayIpPage = ({form: {texts, product, read, write, param}, onNext}: PluginPageProps<GatewayIpForm>) => {
    const send = usePluginAction();
    const {working, failed, run} = useTask();
    const [draft, setIp] = useState<string | undefined>(undefined);
    const [known, setKnown] = useState("");
    const ip = draft ?? known;

    useEffect(() => {
        void send({type: read, ...toProduct(product)}).then((answer) => setKnown(propertyOf(answer, param) ?? ""), () => undefined);
    }, [send, read, product, param]);

    if (working) {
        return <Working/>;
    }
    return <PageCard title={texts.IpAddress}>
        <form className="space-y-4" onSubmit={onSubmitOf(() => void run(async () => {
            if (!succeeded(await send({type: write, ...toProduct(product), params: {[param]: ip.trim()}}))) {
                return false;
            }
            onNext();
        }))}>
            <IpInput label={texts.IpAddress} value={ip} onChange={setIp}/>
            {failed && <Notice tone="alarm">{texts.IpInvalidErrorMessage}</Notice>}
            <NextButton disabled={!isIpAddress(ip)}/>
        </form>
    </PageCard>;
};

type CameraResult = {model: string, serial: string};

/** Signs in to the camera with its address and password, then shows which one answered. */
export const CameraPage = ({form: {texts}, onChange, onNext}: PluginPageProps) => {
    const send = usePluginAction();
    const {working, run} = useTask();
    const [ip, setIp] = useState("");
    const [password, setPassword] = useState("");
    const [wrong, setWrong] = useState<"ip" | "password" | "both" | undefined>(undefined);
    const [found, setFound] = useState<CameraResult | undefined>(undefined);

    if (working) {
        return <Working>{texts.PendingText}</Working>;
    }
    if (found) {
        return <PageCard title={texts.DetectedCameraDetailsTag}>
            <dl className="space-y-3">
                <div><dt className="text-sm text-ink-soft">{texts.DetectedCameraTypeTag}</dt><dd>{found.model}</dd></div>
                <div><dt className="text-sm text-ink-soft">{texts.DetectedCameraSerialNumberTag}</dt><dd>{found.serial}</dd></div>
            </dl>
            <NextButton onClick={() => onNext()}/>
        </PageCard>;
    }
    const check = () => void run(async () => {
        setWrong(undefined);
        try {
            const answer = await send({type: "GetCameraDetails", ...toProduct(CAMERA), params: {password, IPAddress: ip.trim()}});
            if (!succeeded(answer)) {
                const reason = propertyOf(answer, "errorCode");
                setWrong(reason === "Unauthorized" ? "password" : reason === "ConnectFailure" ? "ip" : "both");
                return;
            }
            onChange({config: {IP: ip.trim()}, volatile: {password}});
            setFound({model: propertyOf(answer, "model") ?? "", serial: propertyOf(answer, "serial") ?? ""});
        } catch {
            setWrong("both");
        }
    });
    return <PageCard title={texts.EnterIP}>
        <form className="space-y-4" onSubmit={onSubmitOf(check)}>
            <p>{texts.IPAddressLabel}</p>
            <IpInput label={texts.IPAddressLabel} value={ip} onChange={setIp}/>
            <p className="text-sm text-ink-soft">{texts.IPAddressInfoTag}</p>
            {(wrong === "ip" || wrong === "both") && <Notice tone="alarm">{texts.IPInvalidErrorMessage}</Notice>}
            <h2 className="text-lg font-semibold tracking-tight">{texts.EnterPassword}</h2>
            <p>{texts.PasswordLabelExplain}</p>
            <Input type="password" autoComplete="off" aria-label={texts.PasswordPlaceholder} placeholder={texts.PasswordPlaceholder} maxLength={8} value={password} onChange={(event) => setPassword(event.target.value)}/>
            <p className="text-sm text-ink-soft">{texts.PasswordHelp}</p>
            {(wrong === "password" || wrong === "both") && <Notice tone="alarm">{texts.PasswordInvalidErrorMessage}</Notice>}
            <NextButton disabled={!isIpAddress(ip) || !password}/>
        </form>
    </PageCard>;
};

/** Pairs the controller with the gateway of the heating: its address, unless the controller found it, then the login. */
export const HeatingPairingPage = ({form: {texts}, onNext}: PluginPageProps) => {
    const send = usePluginAction();
    const {working, failed, run, forget} = useTask();
    const [searched, setSearched] = useState(false);
    const [ip, setIp] = useState("");
    const [reached, setReached] = useState(false);
    const [userName, setUserName] = useState("");
    const [pin, setPin] = useState("");

    useEffect(() => {
        void send({type: "GetPairingStatus", ...toProduct(HEATING)}).then((answer) => {
            const address = propertyOf(answer, "ipAddress");
            const user = propertyOf(answer, "userName");
            if (address && user) {
                setIp(address);
                setUserName(user);
                setReached(true);
            }
        }, () => undefined).then(() => setSearched(true));
    }, [send]);

    const pair = (login: Record<string, string>) =>
        send({type: "SetPairingParameters", ...toProduct(HEATING), params: {ipAddress: ip.trim(), ...login}});

    if (!searched || working) {
        return <Working/>;
    }
    if (!reached) {
        return <PageCard title={texts.IpAddress}>
            <form className="space-y-4" onSubmit={onSubmitOf(() => void run(async () => {
                const answer = await pair({});
                if (!succeeded(answer) || !propertyOf(answer, "ipAddress")) {
                    return false;
                }
                setUserName(propertyOf(answer, "userName") ?? "");
                setReached(true);
            }))}>
                <p>{texts.NotFoundMessage}</p>
                <IpInput label={texts.IpAddress} value={ip} onChange={setIp}/>
                {failed && <Notice tone="alarm">{texts.IpInvalidErrorMessage}</Notice>}
                <NextButton disabled={!isIpAddress(ip)}/>
            </form>
        </PageCard>;
    }
    return <PageCard title={texts.CredentialsTitle}>
        <p>{texts.IpAddress}: {ip}</p>
        <form className="space-y-4" onSubmit={onSubmitOf(() => void run(async () => {
            const answer = await pair({userName, pin});
            const paired = answer.properties?.isPairingCompleted;
            if (!succeeded(answer) || !paired || paired === "False") {
                return false;
            }
            onNext();
        }))}>
            <label className="block text-sm font-medium text-ink">
                {texts.UsernameTag}
                <Input className="mt-2" autoComplete="off" value={userName} onChange={(event) => {
                    setUserName(event.target.value);
                    forget();
                }}/>
            </label>
            <label className="block text-sm font-medium text-ink">
                {texts.PinTag} (XXXX{texts.PinSideText})
                <Input className="mt-2" type="password" autoComplete="off" maxLength={4} value={pin} onChange={(event) => {
                    setPin(event.target.value);
                    forget();
                }}/>
            </label>
            <p className="text-sm text-ink-soft">{texts.PinInfoText}</p>
            {failed && <Notice tone="alarm"><b>{texts.BusVersionErrorTitle}</b><br/>{texts.BusVersionErrorText}</Notice>}
            <NextButton disabled={!userName.trim() || pin.length !== 4}/>
        </form>
    </PageCard>;
};

/** The address of the computer that WakeOnLan is to start. */
export const MacAddressPage = ({form: {texts}, deviceId, onNext}: PluginPageProps) => {
    const capabilityId = useCapabilities(deviceId)?.[0]?.id;
    const configure = useConfigureCapability();
    const {working, failed, run} = useTask();
    const [mac, setMac] = useState("");

    if (!capabilityId || working) {
        return <Working/>;
    }
    return <PageCard title={texts.MacAddressTitleTag}>
        <form className="space-y-4" onSubmit={onSubmitOf(() => void run(async () => {
            await configure(capabilityId, {MACAddress: mac});
            onNext();
        }))}>
            <Input aria-label={texts.MacAddressTitleTag} autoComplete="off" placeholder="00:1A:2B:3C:4D:5E" value={mac} onChange={(event) => setMac(formatMac(event.target.value))}/>
            <p className="text-sm text-ink-soft">{texts.SettingsTag}</p>
            {failed && <SaveFailed/>}
            <NextButton disabled={mac.length !== 17}/>
        </form>
    </PageCard>;
};
