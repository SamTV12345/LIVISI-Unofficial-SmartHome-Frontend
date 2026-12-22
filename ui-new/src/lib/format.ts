/** `20,8` in German, `20.8` in English; always one digit after the point. */
export const formatDecimal = (value: number, language: string): string =>
    new Intl.NumberFormat(language, {minimumFractionDigits: 1, maximumFractionDigits: 1}).format(value);

export const formatDegrees = (value: number, language: string): string => `${formatDecimal(value, language)}°`;

export const formatPercent = (value: number): string => `${Math.round(value)} %`;
