import type {ReactNode} from "react";
import {cn} from "@/lib/utils";

const TONES = {alarm: "bg-alarm text-alarm-ink", warn: "bg-warn text-warn-ink", ok: "bg-ok text-ok-ink"};

type NoticeProps = {
    tone: keyof typeof TONES,
    children: ReactNode,
    className?: string
};

/** A message inside a page. An alarm is read out at once, everything else when there is a pause. */
export const Notice = ({tone, children, className}: NoticeProps) =>
    <div role={tone === "alarm" ? "alert" : "status"} className={cn("rounded-xl px-4 py-3", TONES[tone], className)}>{children}</div>;
