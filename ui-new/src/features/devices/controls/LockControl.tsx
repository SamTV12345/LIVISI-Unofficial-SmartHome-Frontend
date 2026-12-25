import {useState, type FormEvent} from "react";
import {Lock, LockOpen} from "lucide-react";
import {useTranslation} from "react-i18next";
import {ConfirmButton} from "@/components/ui/ConfirmButton";
import {Notice} from "@/components/ui/Notice";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import {Input} from "@/components/ui/TextInput";
import {useDeviceCommand} from "@/features/devices/controls/useDeviceCommand";
import {booleanState} from "@/features/devices/deviceModel";
import {propertyOf, succeeded, type PluginAnswer} from "@/features/devices/pluginPages/pluginAction";
import {useCapabilities} from "@/features/devices/pluginPages/useCapabilities";
import type {Device} from "@/models/Device";

const PIN = /^\d{4,10}$/;
const MINUTE = 60_000;

type UnlockFormProps = {pending: boolean, error?: string, onUnlock: (pin: string) => void, onCancel: () => void};

/** Asks for the PIN each time; it is never kept. */
const UnlockForm = ({pending, error, onUnlock, onCancel}: UnlockFormProps) => {
    const {t} = useTranslation();
    const [pin, setPin] = useState("");
    const submit = (event: FormEvent) => {
        event.preventDefault();
        setPin("");
        onUnlock(pin);
    };
    return <form onSubmit={submit} className="flex flex-col gap-3">
        <label className="flex flex-col gap-1 text-sm text-ink-soft">
            {t("ui_new.device_controls.lock_pin")}
            <Input type="password" inputMode="numeric" autoComplete="off" maxLength={10} value={pin} onChange={(event) => setPin(event.target.value.replace(/\D/g, ""))}/>
        </label>
        {error && <Notice tone="alarm">{error}</Notice>}
        <PrimaryButton type="submit" filled disabled={pending || !PIN.test(pin)}><LockOpen size={18} aria-hidden/>{t("ui_new.device_controls.lock_open")}</PrimaryButton>
        <PrimaryButton onClick={onCancel}>{t("ui_new.remove_device.cancel")}</PrimaryButton>
    </form>;
};

/** Locks a front door and unlocks it, the latter with the PIN if it has one. */
export const LockControl = ({device}: {device: Device}) => {
    const {t} = useTranslation();
    const {run, pending} = useDeviceCommand();
    const capabilities = useCapabilities(device.id);
    const [asking, setAsking] = useState(false);
    const [error, setError] = useState<string>();
    const lock = booleanState(device, "lockState");
    if (!lock) return null;

    const send = (type: string, params?: Record<string, string>, quiet?: boolean) =>
        run({capabilityId: lock.capabilityId, namespace: device.product, type, params}, {quiet});

    const whyRefused = async (answer: PluginAnswer | undefined): Promise<string> => {
        const reason = answer && propertyOf(answer, "error");
        if (reason !== "InvalidPin" && reason !== "TooManyAttempts") return t("ui_new.device_controls.failed");
        const state = (await send("GetPinLockState", undefined, true))?.properties;
        const retries = Number(state?.numberOfAvailableRetries);
        if (reason === "InvalidPin" && retries > 0) return t("ui_new.device_controls.lock_wrong_pin", {count: retries});
        const wait = Math.ceil((Date.parse(String(state?.blockedUntil)) - Date.now()) / MINUTE);
        return wait > 0 ? t("ui_new.device_controls.lock_blocked", {count: wait}) : t("ui_new.device_controls.lock_blocked_long");
    };

    const unlock = async (pin?: string) => {
        setError(undefined);
        const answer = await send("Unlock", pin ? {pin} : undefined, pin !== undefined);
        if (pin === undefined) return;
        if (answer && succeeded(answer)) setAsking(false);
        else setError(await whyRefused(answer));
    };

    if (!lock.value) return <PrimaryButton filled disabled={pending} onClick={() => void send("Lock")}>
        <Lock size={18} aria-hidden/>{t("ui_new.device_controls.lock_close")}
    </PrimaryButton>;
    // Until it is known whether there is a PIN, nothing can be sent that makes sense.
    if (!capabilities) return <PrimaryButton disabled><LockOpen size={18} aria-hidden/>{t("ui_new.device_controls.lock_open")}</PrimaryButton>;
    const hasPin = capabilities.some(({id, config}) => id === lock.capabilityId && config.hasPin === true);
    if (!hasPin) return <ConfirmButton disabled={pending} warning={t("ui_new.device_controls.lock_open_warning")} onConfirm={() => void unlock()}>
        <LockOpen size={18} aria-hidden/>{t("ui_new.device_controls.lock_open")}
    </ConfirmButton>;
    return asking
        ? <UnlockForm pending={pending} error={error} onUnlock={(pin) => void unlock(pin)} onCancel={() => {
            setAsking(false);
            setError(undefined);
        }}/>
        : <PrimaryButton onClick={() => setAsking(true)}><LockOpen size={18} aria-hidden/>{t("ui_new.device_controls.lock_open")}</PrimaryButton>;
};
