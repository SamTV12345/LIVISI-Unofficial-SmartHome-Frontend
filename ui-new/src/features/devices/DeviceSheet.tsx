import type {ReactNode} from "react";
import * as Dialog from "@radix-ui/react-dialog";
import {X} from "lucide-react";
import {useTranslation} from "react-i18next";

type DeviceSheetProps = {
    /** Read out when the sheet opens. */
    title: string,
    onClose: () => void,
    children: (closeButton: ReactNode) => ReactNode
};

/** A dialog that comes up from the lower edge, where the thumb is. The page behind stays where it was. */
export const DeviceSheet = ({title, onClose, children}: DeviceSheetProps) => {
    const {t} = useTranslation();
    return <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
        <Dialog.Portal>
            <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60"/>
            <Dialog.Content
                aria-describedby={undefined}
                className="fixed inset-x-0 bottom-0 z-50 mx-auto max-h-[88dvh] max-w-xl animate-sheet-in overflow-y-auto overscroll-contain rounded-t-3xl bg-surface px-5 pt-5 pb-[max(1.75rem,env(safe-area-inset-bottom))] outline-none"
            >
                <Dialog.Title className="sr-only">{title}</Dialog.Title>
                {children(
                    <Dialog.Close aria-label={t("ui_new.common.close")} className="grid size-11 shrink-0 place-items-center rounded-full bg-surface-soft">
                        <X size={20} aria-hidden/>
                    </Dialog.Close>
                )}
            </Dialog.Content>
        </Dialog.Portal>
    </Dialog.Root>;
};
