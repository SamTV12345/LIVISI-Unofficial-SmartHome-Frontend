import type {ComponentProps} from "react";
import * as CheckboxPrimitive from "@radix-ui/react-checkbox";
import {CheckIcon} from "lucide-react";
import {cn} from "@/lib/utils";

export const Checkbox = ({className, ...props}: ComponentProps<typeof CheckboxPrimitive.Root>) => (
    <CheckboxPrimitive.Root
        className={cn("size-6 shrink-0 rounded-md border-2 border-switch-off disabled:opacity-50 data-[state=checked]:border-brand data-[state=checked]:bg-brand", className)}
        {...props}
    >
        <CheckboxPrimitive.Indicator className="flex items-center justify-center text-brand-ink">
            <CheckIcon size={18}/>
        </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
);
