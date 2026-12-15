import {AccordionContent, AccordionItem, AccordionTrigger} from "@/components/ui/Accordion";
import {Device} from "@/models/Device";
import {FC} from "react";
import {UserStorage} from "@/models/UserStorage";
import {DeviceDecider} from "@/features/devices/DeviceDecider";
import {useTranslation} from "react-i18next";

type CategoriesProps = {
    userStorage: UserStorage
}

export const Category:FC<CategoriesProps> = ({userStorage})=>{
            const {t} = useTranslation()

            return <AccordionItem value={userStorage.key} className="rounded">
                <AccordionTrigger className="text-center ml-2">{t(userStorage.key.toLowerCase())}</AccordionTrigger>
                <AccordionContent>
                    <div className="grid grid-cols-2 gap-4 p-2">
                        {userStorage.devices&&userStorage.devices.map((device: Device)=><DeviceDecider key={device.id} device={device}/>)}
                    </div>
                </AccordionContent>
            </AccordionItem>
}
