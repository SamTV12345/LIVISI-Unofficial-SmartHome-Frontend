import * as React from "react";
import renderer, {act} from "react-test-renderer";
import {useDebounce} from "../useDebounce";

const Probe = ({value, onSettled}: {value: number, onSettled: (value: number) => void}) => {
    useDebounce(() => onSettled(value), 200, value);
    return null;
};

const later = (ms: number) => act(async () => { jest.advanceTimersByTime(ms); });

describe("useDebounce", () => {
    beforeEach(() => jest.useFakeTimers());
    afterEach(() => jest.useRealTimers());

    it("tells only the last of several quick changes, and nothing at the start", async () => {
        const onSettled = jest.fn();
        let tree!: renderer.ReactTestRenderer;
        const show = (value: number) => act(async () => {
            const probe = <Probe value={value} onSettled={onSettled}/>;
            if (tree) tree.update(probe);
            else tree = renderer.create(probe);
        });
        await show(20);
        await later(1000);
        expect(onSettled).not.toHaveBeenCalled();

        await show(21);
        await later(150);
        await show(22);
        await later(150);
        expect(onSettled).not.toHaveBeenCalled();
        await later(50);
        expect(onSettled.mock.calls).toEqual([[22]]);

        await later(1000);
        await show(22);
        await later(1000);
        expect(onSettled).toHaveBeenCalledTimes(1);
    });
});
