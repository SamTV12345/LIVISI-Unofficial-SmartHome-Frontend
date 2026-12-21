import {FC} from "react";
import {PrimaryButton} from "@/components/ui/PrimaryButton";
import * as Dialog from "@radix-ui/react-dialog";
import {cn} from "@/lib/utils";
import {CheckCircle2, CircleX} from "lucide-react";
import {useTranslation} from "react-i18next";

type AlertDialogProps = {
    open: boolean,
    setOpen: (value: boolean) => void,
    msg?: string
    status: "error"|"success"
}

export const AlertDialog: FC<AlertDialogProps> = ({setOpen,open,msg, status})=>{
    const {t} = useTranslation();
    return <Dialog.Root open={open}>
        <Dialog.Portal>
            <Dialog.Overlay className={cn( "bg-background fixed inset-0")} />
            <Dialog.Content  className="shadow-none bg-background p-5 h-full w-full fixed left-0 grid place-items-center">
                <div className="block w-full">
                <div className="flex justify-center flex-col">
                    {status === "error" && <>
                        <CircleX className="h-20 w-20 self-center text-red-600" strokeWidth={1.6}/>
                        <div className="text-2xl self-center text-red-600">{t("ui_new.alert.error_title")}</div>
                    </>
                    }
                    {
                        status === "success" && <><CheckCircle2 className="h-20 w-20 self-center text-green-green" strokeWidth={1.6}/>
                            <div className="text-green-green text-2xl self-center">{t("ui_new.alert.success_title")}</div>
                        </>
                    }
                </div>
                    {msg && <div className="mt-10 mb-5 text-center text-slate-600 dark:text-slate-300">{msg}</div>}
                <PrimaryButton className="w-full" filled onClick={() => {
                    setOpen(false)
                }}>{t("ui_new.common.close")}</PrimaryButton>
                </div>
            </Dialog.Content>
        </Dialog.Portal>
    </Dialog.Root>
}
