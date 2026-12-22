import type {DataPoint} from "@/components/charts/chartOptions";

/** The smallest span in degrees that is drawn over the full height, so that noise stays flat. */
const MIN_SPAN = 3;
const PADDING = 3;

/** The course of the values as an SVG path, by time from left to right. Undefined when there is no course to draw. */
export const sparklinePath = (points: DataPoint[], width: number, height: number): string | undefined => {
    if (points.length < 2) return undefined;
    const times = points.map((point) => Date.parse(point.timeString));
    const values = points.map((point) => point.value);
    const start = times[0];
    const duration = times[times.length - 1] - start;
    if (duration <= 0) return undefined;

    const low = Math.min(...values);
    const high = Math.max(...values);
    const span = Math.max(MIN_SPAN, high - low);
    const middle = (low + high) / 2;
    const usable = height - 2 * PADDING;
    return values
        .map((value, index) => {
            const x = (times[index] - start) / duration * width;
            const y = height / 2 - (value - middle) / span * usable;
            return `${index === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
        })
        .join(" ");
};
