import type {ComponentProps} from "react";
import {useFormStatus} from "react-dom";
import {PrimaryButton} from "@/components/ui/PrimaryButton";

/** Submits the form it is in and is busy for as long as the form's action runs. */
export const SubmitButton = ({disabled, ...props}: Omit<ComponentProps<typeof PrimaryButton>, "type" | "filled">) => {
    const {pending} = useFormStatus();
    return <PrimaryButton type="submit" filled disabled={disabled || pending} aria-busy={pending} {...props}/>;
};
