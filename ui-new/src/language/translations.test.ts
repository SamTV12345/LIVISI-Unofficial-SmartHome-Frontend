import { describe, expect, it } from "vitest";
import de from "@/language/json/de.json";
import en from "@/language/json/en.json";
import fr from "@/language/json/fr.json";

const keysOf = (value: unknown, prefix = ""): string[] =>
  typeof value === "object" && value !== null
    ? Object.entries(value).flatMap(([key, child]) => keysOf(child, prefix + key + "."))
    : [prefix.slice(0, -1)];

// The new UI lives in the "ui_new" namespace and is translated completely. German is the source language.
const uiNewKeys = (translations: { ui_new: unknown }) => keysOf(translations.ui_new).sort();

describe("translations of the UI", () => {
  const german = uiNewKeys(de);

  it.each([
    ["English", en],
    ["French", fr]
  ])("%s has exactly the keys of the German ui_new namespace", (_language, translations) => {
    const keys = uiNewKeys(translations);
    expect(german.filter((key) => !keys.includes(key))).toEqual([]);
    expect(keys.filter((key) => !german.includes(key))).toEqual([]);
  });

  it.each([
    ["German", de],
    ["English", en],
    ["French", fr]
  ])("%s has no empty texts", (_language, translations) => {
    const empty = keysOf(translations.ui_new).filter((key) => {
      const value = key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], translations.ui_new);
      return value === "";
    });
    expect(empty).toEqual([]);
  });

  const textAt = (translations: { ui_new: unknown }, key: string) =>
    String(key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], translations.ui_new));
  const placeholders = (text: string) => (text.match(/\{\{\w+\}\}/g) ?? []).sort().join();

  it.each([
    ["English", en],
    ["French", fr]
  ])("%s uses the same placeholders as German", (_language, translations) => {
    const different = german.filter((key) => placeholders(textAt(de, key)) !== placeholders(textAt(translations, key)));
    expect(different).toEqual([]);
  });

  it.each([
    ["German", de],
    ["English", en],
    ["French", fr]
  ])("%s has no malformed placeholders", (_language, translations) => {
    expect(german.filter((key) => /(^|[^{])\{[^{]/.test(textAt(translations, key)))).toEqual([]);
  });
});
