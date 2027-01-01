//! Settings store: optimistic updates, slider preview/commit and line-height clamp.

import { batch, setColorScheme, signal } from "nsh";
import { toast } from "novelty-ui";
import * as data from "../data";

const settingsState = signal<data.Settings>(data.DEFAULT_SETTINGS);
let previewSnapshot: data.Settings | null = null;
/** Saves run one at a time, in the order the changes were made. */
let saveQueue: Promise<void> = Promise.resolve();
/** Bumped by every change: a save or rollback from an older one must not win. */
let revision = 0;

/**
 * Queues saving `next`. If it fails and nothing newer has been chosen since,
 * `rollback` is put back on screen and the failure is told; a newer change
 * already queued behind it carries the final state, so neither happens then.
 */
function queueSave(next: data.Settings, rollback: data.Settings | null): Promise<void> {
  const mine = ++revision;
  const before = saveQueue;
  const run = (async () => {
    await before;
    try {
      await data.saveSettings(next);
    } catch (e) {
      if (revision !== mine) return;
      if (rollback !== null) applySettings(rollback);
      toast(data.errorMessage(e, "設定を保存できませんでした"), "error");
    }
  })();
  saveQueue = run;
  return run;
}

/** The settings the app runs with (tracked where read). */
export const settings = (): data.Settings => settingsState();

function applySettings(next: data.Settings): void {
  settingsState.set(next);
  setColorScheme(next.themeMode);
}

/**
 * Scrolling to the next episode and vertical text cannot both be on: the one
 * just turned on wins, and a saved pair from before the rule keeps scrolling.
 */
function exclusive(next: data.Settings, turnedOn?: "isContinuousScroll" | "isVertical"): void {
  if (!next.isContinuousScroll || !next.isVertical) return;
  if (turnedOn === "isVertical") next.isContinuousScroll = false;
  else next.isVertical = false;
}

/** Loads stored settings and applies the appearance. */
export async function reloadSettings(): Promise<void> {
  revision += 1; // A save still queued from before must not roll this back.
  const loaded = await data.loadSettings();
  exclusive(loaded);
  applySettings(loaded);
}

/** Updates one setting optimistically; rolls back and reports if saving fails. */
export async function updateSetting<K extends keyof data.Settings>(
  key: K,
  value: data.Settings[K],
): Promise<void> {
  previewSnapshot = null;
  const previous = settingsState();
  const next = { ...previous, [key]: value };
  if (
    key === "isRubyEnabled" &&
    value === true &&
    next.lineHeight < data.MIN_LINE_HEIGHT_WITH_RUBY
  ) {
    next.lineHeight = data.MIN_LINE_HEIGHT_WITH_RUBY;
  }
  if ((key === "isContinuousScroll" || key === "isVertical") && value === true) {
    exclusive(next, key);
  }
  batch(() => applySettings(next));
  await queueSave(next, previous);
}

/** Updates a slider value locally while dragging; call commitSettings on release. */
export function previewSetting<K extends keyof data.Settings>(
  key: K,
  value: data.Settings[K],
): void {
  if (previewSnapshot === null) previewSnapshot = settingsState();
  revision += 1; // The commit on release carries this; an older save must not roll it back.
  applySettings({ ...settingsState(), [key]: value });
}

/** Saves the settings after a preview; rolls back on failure. */
export async function commitSettings(): Promise<void> {
  const snapshot = previewSnapshot;
  previewSnapshot = null;
  await queueSave(settingsState(), snapshot);
}
