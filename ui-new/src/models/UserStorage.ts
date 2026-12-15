import {UserStorageValue} from "@/models/UserStorageValue";
import {Device} from "@/models/Device";

export type UserStorage = {
    partition: string,
    modifiedTime: string,
    key: string,
    value: UserStorageValue |string,
    devices?: Device[]
}
