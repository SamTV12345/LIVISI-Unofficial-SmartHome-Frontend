import {useEffect, useState} from "react";
import {type InclusionData, loadInclusionData} from "@/features/devices/wizard/inclusion";

/** What the original app knows about the device types; `undefined` while it loads. */
export const useInclusionData = (): InclusionData | undefined => {
    const [data, setData] = useState<InclusionData | undefined>(undefined);
    useEffect(() => {
        let active = true;
        void loadInclusionData().then((loaded) => {
            if (active) {
                setData(loaded);
            }
        });
        return () => {
            active = false;
        };
    }, []);
    return data;
};
