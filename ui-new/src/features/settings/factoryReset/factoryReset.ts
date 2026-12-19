/** The reset is only sent once the user has typed the word the page asks for. */
export const isResetConfirmed = (typed: string, word: string) =>
    word.trim() !== "" && typed.trim().toLocaleUpperCase() === word.trim().toLocaleUpperCase();
