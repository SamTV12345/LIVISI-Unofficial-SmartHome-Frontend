import {useState} from "react";
import {AREAS, type Area} from "@/features/home/homeModel";

const KEY = "home-open-areas";

const stored = (): Area[] => {
    try {
        const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
        return Array.isArray(saved) ? AREAS.filter((area) => saved.includes(area)) : [];
    } catch {
        return [];
    }
};

/** Which areas are unfolded. Whoever always wants to see the climate opens it once. */
export const useOpenAreas = () => {
    const [open, setOpen] = useState(stored);
    const toggle = (area: Area) => {
        const next = open.includes(area) ? open.filter((other) => other !== area) : [...open, area];
        setOpen(next);
        try {
            localStorage.setItem(KEY, JSON.stringify(next));
        } catch {
            // Then it is only for now.
        }
    };
    return {open, toggle};
};
