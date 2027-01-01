//! Where each work was left, for reading on while the app is open.

import type { Novel } from "../data";
import type { WorkId } from "./nav";

const left: Record<string, { episode: number; read: number } | undefined> = {};

const keyOf = (work: WorkId) => `${work.source}:${work.workId}`;

/** `read` is how much of the episode is read, 0 to 1. */
export const leaveAt = (work: WorkId, episode: number, read: number): void => {
  left[keyOf(work)] = { episode, read };
};

export const leftIn = (work: WorkId, episode: number): number => {
  const at = left[keyOf(work)];
  return at?.episode === episode ? at.read : 0;
};

/** From here on an episode is read to its end. */
const END = 0.999;

/** Where reading goes on: the episode opened last, or the next one once that is read to its end. */
/**
 * The episode after (or before) `episode` in the contents as known: numbers
 * may skip, and a skipped number is not an episode. Where the contents are
 * not known that far, the next number stands in.
 */
export const neighborOf = (
  indexes: readonly number[],
  episode: number,
  delta: 1 | -1,
  total?: number | null,
): number | null => {
  const known = [...new Set(indexes)].sort((a, b) => a - b);
  if (delta > 0) {
    const next = known.find((index) => index > episode);
    if (next !== undefined) return next;
    // Past every known entry: another episode only if the work has more
    // entries than are known, or nothing of the contents is known at all.
    if (known.length === 0)
      return total === null || total === undefined || episode < total ? episode + 1 : null;
    return total !== null && total !== undefined && known.length < total ? episode + 1 : null;
  }
  const before = known.filter((index) => index < episode).at(-1);
  if (before !== undefined) return before;
  if (known.length === 0) return episode > 1 ? episode - 1 : null;
  return episode > (known[0] ?? episode) ? episode - 1 : null;
};

export const nextPlace = (
  work: WorkId,
  last: number,
  total: Novel["generalAllNo"],
  indexes: readonly number[] = [],
): { episode: number; read: number } => {
  const read = leftIn(work, last);
  const next = read >= END ? neighborOf(indexes, last, 1, total) : null;
  // shortcut: an episode of one page never counts as read; keep the last page's number when it matters.
  return next !== null && next !== last ? { episode: next, read: 0 } : { episode: last, read };
};

/** Whether a short story was left on the way: it is read on from there, and else from its start. */
export const leftHalfway = (work: WorkId): boolean => {
  const read = leftIn(work, 1);
  return read > 0 && read < END;
};
