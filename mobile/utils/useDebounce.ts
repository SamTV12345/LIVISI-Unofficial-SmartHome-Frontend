import {useEffect, useRef} from "react";

/** Calls `fn` once `value` changed and then stayed the same for `wait` milliseconds. */
export const useDebounce = <T>(fn: () => void, wait: number, value: T): void => {
    const latest = useRef(fn);
    const known = useRef(value);

    useEffect(() => {
        latest.current = fn;
    });

    useEffect(() => {
        if (Object.is(known.current, value)) {
            return;
        }
        const timer = setTimeout(() => {
            known.current = value;
            latest.current();
        }, wait);
        return () => clearTimeout(timer);
    }, [value, wait]);
};
