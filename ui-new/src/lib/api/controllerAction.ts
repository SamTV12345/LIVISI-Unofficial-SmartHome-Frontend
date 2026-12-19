import type {Device} from "@/models/Device";

/** `crypto.randomUUID` needs a secure context; the UI also runs over plain http on a LAN. */
export const newActionId = () => {
    const bytes = new Uint8Array(16);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
};

export const findController = (devices: Record<string, Device>) =>
    Object.values(devices).find((device) => device.type === "SHCA" || device.type === "SHC");

/** An action for the controller itself, shaped like the original app sends it. */
export const controllerAction = (controller: Device, type: string) => ({
    id: newActionId(),
    type,
    target: "/device/" + controller.id,
    namespace: controller.product ?? "core.RWE"
});
