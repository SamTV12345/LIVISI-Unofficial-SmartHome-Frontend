import {useCallback} from "react";
import {newActionId} from "@/lib/api/controllerAction";
import {actionRequest, useAction} from "@/lib/api/openapiClient";

type PluginAction = {
    type: string,
    namespace: string,
    target: string,
    params?: Record<string, string | number | boolean>
};

export type PluginAnswer = {resultCode?: string, properties?: Record<string, unknown> | null};

/** Sends an action to a plugin's driver on the controller; what it answers says whether it worked. */
export const usePluginAction = () => {
    const {mutateAsync} = useAction({failed: false});
    return useCallback(async ({params = {}, ...action}: PluginAction) =>
        await mutateAsync(actionRequest({
            id: newActionId(),
            ...action,
            params: Object.fromEntries(Object.entries(params).map(([name, value]) => [name, {type: "Constant", value}]))
        })) as PluginAnswer, [mutateAsync]);
};

/** `ENTR.Yale/2.0` as the target and namespace of an action. */
export const toProduct = (product: string) => ({target: "/product/" + product, namespace: product.split("/")[0]});

export const succeeded = (answer: PluginAnswer): boolean => answer.resultCode === "Success";

export const propertyOf = (answer: PluginAnswer, name: string): string | undefined => {
    const value = answer.properties?.[name];
    return typeof value === "string" && value ? value : undefined;
};
