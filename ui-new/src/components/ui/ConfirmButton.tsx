import {useState, type ReactNode} from "react";
import {useTranslation} from "react-i18next";
import {PrimaryButton} from "@/components/ui/PrimaryButton";

type Props = {children: ReactNode, /** What happens, asked before it does. */ warning: string, disabled?: boolean, onConfirm: () => void};

/** Asks once more before it does something that cannot be taken back at once. */
export const ConfirmButton = ({children, warning, disabled, onConfirm}: Props) => {
    const {t} = useTranslation();
    const [asking, setAsking] = useState(false);
    if (!asking) return <PrimaryButton disabled={disabled} onClick={() => setAsking(true)}>{children}</PrimaryButton>;
    return <div className="space-y-3">
        <p role="alert" className="text-sm text-alarm-text">{warning}</p>
        <div className="flex flex-col gap-2 sm:flex-row">
            <PrimaryButton filled status="error" disabled={disabled} onClick={() => {
                setAsking(false);
                onConfirm();
            }}>{children}</PrimaryButton>
            <PrimaryButton status="warning" onClick={() => setAsking(false)}>{t("ui_new.remove_device.cancel")}</PrimaryButton>
        </div>
    </div>;
};
