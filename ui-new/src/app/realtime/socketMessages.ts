import type {SocketMessage} from "@/models/SocketMessage";

type Listener = (message: SocketMessage) => void;

const listeners = new Set<Listener>();

/** Every event of the controller, as it arrives; for pages that wait for one specific event. */
export const subscribeToSocketMessages = (listener: Listener): (() => void) => {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
};

export const publishSocketMessage = (message: SocketMessage) => {
    for (const listener of [...listeners]) {
        listener(message);
    }
};
