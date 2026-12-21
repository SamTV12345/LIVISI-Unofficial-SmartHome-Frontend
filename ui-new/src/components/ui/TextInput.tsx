import {ChangeEventHandler, FC} from "react";

type InputProps = {
    value?: string|number,
    onChange?: ChangeEventHandler<HTMLInputElement>,
    placeholder?: string,
    type?: string,
}


export const Input:FC<InputProps> = ({
    type ="text",onChange,value,placeholder
                                     })=>{
    return <input type={type} onChange={onChange} value={value} placeholder={placeholder} className="w-full rounded-lg border border-input bg-transparent px-3 py-2"/>
}
