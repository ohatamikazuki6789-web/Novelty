//! Settings repository.

import { Storage } from "nsh";
import type { Settings } from "./types";

export const DEFAULT_SETTINGS: Settings = {
  themeMode: "system",
  fontSize: 16,
  lineHeight: 1.5,
  isVertical: false,
  isIncognito: false,
  isPageFlip: false,
  isEdgeTapMove: true,
  isContinuousScroll: true,
  readerFont: "mincho",
  readerWeight: "bold",
  readerBackground: "system",
  isRubyEnabled: true,
  isOfflineMode: false,
  isPreview: false,
  declinedVersion: "",
};

/** Ruby is half the size of the text, and sits between the lines. */
export const MIN_LINE_HEIGHT_WITH_RUBY = 1.5;
export const MIN_LINE_HEIGHT_WITHOUT_RUBY = 1.0;

/** The app's storage keeps them, not the database: a backup is of the works, and leaves them be. */
const KEY = "settings";

const oneOf = <T extends string>(value: unknown, allowed: readonly T[], fallback: T): T =>
  allowed.includes(value as T) ? (value as T) : fallback;
const boolOf = (value: unknown, fallback: boolean): boolean =>
  typeof value === "boolean" ? value : fallback;
const numberOf = (value: unknown, min: number, max: number, fallback: number): number =>
  typeof value === "number" && Number.isFinite(value)
    ? Math.min(max, Math.max(min, value))
    : fallback;

/** Every field as it should be: a saved value of the wrong kind or out of
 * range falls back alone, and the rest of what was chosen stands. */
export function validatedSettings(saved: Partial<Settings>): Settings {
  const d = DEFAULT_SETTINGS;
  return {
    themeMode: oneOf(saved.themeMode, ["system", "light", "dark"], d.themeMode),
    fontSize: numberOf(saved.fontSize, 10, 30, d.fontSize),
    lineHeight: numberOf(saved.lineHeight, MIN_LINE_HEIGHT_WITHOUT_RUBY, 3, d.lineHeight),
    isVertical: boolOf(saved.isVertical, d.isVertical),
    isIncognito: boolOf(saved.isIncognito, d.isIncognito),
    isPageFlip: boolOf(saved.isPageFlip, d.isPageFlip),
    isEdgeTapMove: boolOf(saved.isEdgeTapMove, d.isEdgeTapMove),
    isContinuousScroll: boolOf(saved.isContinuousScroll, d.isContinuousScroll),
    readerFont: oneOf(saved.readerFont, ["mincho", "gothic"], d.readerFont),
    readerWeight: oneOf(saved.readerWeight, ["standard", "bold", "bolder"], d.readerWeight),
    readerBackground: oneOf(
      saved.readerBackground,
      ["system", "white", "black", "kinari"],
      d.readerBackground,
    ),
    isRubyEnabled: boolOf(saved.isRubyEnabled, d.isRubyEnabled),
    isOfflineMode: boolOf(saved.isOfflineMode, d.isOfflineMode),
    isPreview: boolOf(saved.isPreview, d.isPreview),
    declinedVersion: typeof saved.declinedVersion === "string" ? saved.declinedVersion : "",
  };
}

export async function loadSettings(): Promise<Settings> {
  try {
    const saved = JSON.parse((await Storage.getItem(KEY)) ?? "{}") as Partial<Settings>;
    return validatedSettings(saved ?? {});
  } catch (e) {
    console.log("loadSettings failed", e);
    return DEFAULT_SETTINGS;
  }
}

export const saveSettings = (settings: Settings): Promise<void> =>
  Storage.setItem(KEY, JSON.stringify(settings));
