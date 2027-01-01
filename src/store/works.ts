//! What the app knows of the works.
//!
//! Rust keeps them. It is asked for something once, does all of it, and answers with what is
//! another now, which goes in its place here; the screens show what is here. So what was asked for
//! is never asked for again, and only this file asks (`nsh/native-round-trip` holds it to that).

import { batch, signal, untracked } from "nsh";
import { Reader, type Extent, type Opened, type TextSetting } from "novelty-reader";
import {
  Works,
  type Changes,
  type Folder,
  type Saved,
  type Saving,
  type AuthorBlog,
  type AuthorBlogList,
  type AuthorBlogPost,
  type AuthorBookmarks,
  type Stats,
} from "novelty-works";
import {
  unreadCount,
  type Listed,
  type Novel,
  type RankingInput,
  type SearchInput,
  type Work,
} from "../data";
import type { WorkId } from "./nav";
import { reloadSettings, settings } from "./settings";

export const keyOf = (work: WorkId): string => `${work.source}:${work.workId}`;

/** So many works are kept, those told of last: more than pages are open. */
const KEPT = 16;

const library = signal<Novel[]>([]);
const folders = signal<Folder[]>([]);
const history = signal<Novel[]>([]);
const saved = signal<Saved | null>(null);
const saving = signal<Saving[]>([]);
const works = signal<Record<string, Work>>({});

/** The works of the library. */
export const libraryWorks = (): Novel[] => library();
/** The folders of the library, oldest first. */
export const libraryFolders = (): Folder[] => folders();
/** The works that were read, the last one first. */
export const historyWorks = (): Novel[] => history();
/** The works with saved episodes, once `loadSaved` told of them. */
export const savedWorks = (): Saved | null => saved();
/** The works whose episodes are being saved, or were not all. */
export const savingWorks = (): Saving[] => saving();
export const savingOf = (work: WorkId): Saving | undefined =>
  saving().find((it) => keyOf(it) === keyOf(work));
/** What is known of a work, once `knowWork` or another told of it. */
export const workOf = (work: WorkId): Work | undefined => works()[keyOf(work)];

/** Puts what is another now in its place. */
function apply(changes: Partial<Changes>): void {
  batch(() => {
    if (changes.library) library.set(changes.library);
    if (changes.folders) folders.set(changes.folders);
    if (changes.history) history.set(changes.history);
    if (changes.saved) saved.set(changes.saved);
    if (changes.saving) saving.set(changes.saving);
    const told = Object.fromEntries((changes.works ?? []).map((work) => [keyOf(work), work]));
    if (Object.keys(told).length === 0) return;
    const others = Object.entries(untracked(works)).filter(([key]) => !(key in told));
    works.set(Object.fromEntries([...others, ...Object.entries(told)].slice(-KEPT)));
  });
}
/** Rejects after that, when not all of it was done. */
const change = async (answer: Promise<Changes>): Promise<Changes> => {
  const changes = await answer;
  apply(changes);
  if (changes.error) throw new Error(changes.error);
  return changes;
};

/** Opens what is kept. Rejects with the report when that fails. */
export async function start(): Promise<void> {
  await reloadSettings();
  await change(Works.start());
}
/** Where the report of a failed start is. */
export const reportPath = (): string | null => Works.reportPath() ?? null;

// ------------------------------------------------------------------ one work

/** Tells of a work without asking its site. */
export const knowWork = (work: WorkId) => change(Works.work(work.source, work.workId));
/** Asks the site for a work. */
export const refreshWork = (work: WorkId) => change(Works.refresh(work.source, work.workId));
/** Asks for the whole of its contents, so its unread count can be told. */
const settleUnreadWork = (work: WorkId) => change(Works.settleUnread(work.source, work.workId));

// ------------------------------------------- settling what stands unread
//
// A work read partway with only part of its contents at hand has no
// unread count that can be told, and the library and the history show
// it as not known. That is not left standing: when either is shown,
// such a work is asked for whole, one at a time for each site with a
// breath between, sites in parallel with each other. What failed waits
// longer each time, and asking by hand forgets what was done and what
// failed. The chain is shared, so the library and the history never
// ask one site alongside each other.

const checking = signal<ReadonlySet<string>>(new Set());
/** Whether a work's unread count is being settled now. */
export const isCheckingUnread = (work: WorkId): boolean => checking().has(keyOf(work));
const settling = new Set<string>();
const settledKeys = new Set<string>();
const settleFailures = new Map<string, { count: number; until: number }>();
const settleTimers = new Set<ReturnType<typeof setTimeout>>();
const settleTick = signal(0);
const siteChains = new Map<string, Promise<void>>();

const needsSettling = (novel: Novel): boolean =>
  novel.source !== "hameln" &&
  (!novel.novelUpdatedAt || !novel.generalAllNo || unreadCount(novel) === null);

/** Settles the unread counts of these works that cannot be told yet. */
export function settleUnreadWorks(works: Novel[]): void {
  settleTick();
  if (settings().isOfflineMode) return;
  const now = Date.now();
  const stale = works.filter(
    (n) =>
      needsSettling(n) &&
      !settling.has(keyOf(n)) &&
      !settledKeys.has(keyOf(n)) &&
      (settleFailures.get(keyOf(n))?.until ?? 0) <= now,
  );
  if (stale.length === 0) return;
  for (const n of stale) settling.add(keyOf(n));
  checking.set(new Set([...untracked(checking), ...stale.map(keyOf)]));
  const bySite = new Map<string, Novel[]>();
  for (const n of stale) bySite.set(n.source, [...(bySite.get(n.source) ?? []), n]);
  for (const [source, siteWorks] of bySite) {
    const run = async () => {
      for (const n of siteWorks) {
        try {
          await settleUnreadWork(n);
          settledKeys.add(keyOf(n));
          settleFailures.delete(keyOf(n));
        } catch {
          const count = (settleFailures.get(keyOf(n))?.count ?? 0) + 1;
          const wait = Math.min(30 * 60_000, 30_000 * 2 ** (count - 1));
          settleFailures.set(keyOf(n), { count, until: Date.now() + wait });
          const timer = setTimeout(() => {
            settleTimers.delete(timer);
            settleTick.set(settleTick() + 1);
          }, wait);
          settleTimers.add(timer);
        } finally {
          settling.delete(keyOf(n));
          const next = new Set(untracked(checking));
          next.delete(keyOf(n));
          checking.set(next);
        }
        await new Promise((resolve) => {
          setTimeout(resolve, 400);
        });
      }
    };
    const chained = (siteChains.get(source) ?? Promise.resolve()).then(run, run);
    siteChains.set(source, chained);
    void chained.finally(() => {
      if (siteChains.get(source) === chained) siteChains.delete(source);
    });
  }
}

/** By hand: forget what was settled and what failed, and ask again. */
export function retrySettleUnread(): void {
  settledKeys.clear();
  settleFailures.clear();
  for (const timer of settleTimers) clearTimeout(timer);
  settleTimers.clear();
  settleTick.set(settleTick() + 1);
}
/** Asks for the next part of its contents. */
export const moreContents = (work: WorkId) => change(Works.more(work.source, work.workId));
/** Asks for its contents up to an episode. */
export const contentsUpTo = (work: WorkId, episode: number) =>
  change(Works.contents(work.source, work.workId, episode));

export const addToLibrary = (work: WorkId) => change(Works.add(work.source, work.workId));
export const removeFromLibrary = (work: WorkId, withSaved: boolean) =>
  change(Works.remove(work.source, work.workId, withSaved));
export const recordReading = (work: WorkId, episode: number) =>
  change(Works.read(work.source, work.workId, episode));
export const createFolder = (name: string) => change(Works.createFolder(name));
export const renameFolder = (id: number, name: string) => change(Works.renameFolder(id, name));
export const deleteFolder = (id: number) => change(Works.deleteFolder(id));
/** Puts works in a folder, or unfiles them when it is null. */
export const moveWorksToFolder = (works: WorkId[], folderId: number | null) =>
  change(
    Works.moveToFolder(
      works.map((w) => ({ source: w.source, workId: w.workId })),
      folderId ?? undefined,
    ),
  );
export const removeFromHistory = (work: WorkId) => change(Works.unread(work.source, work.workId));

// ---------------------------------------------------------------- its episodes

export const loadSaved = () => change(Works.saved());
/** Rejects when the site does not give it. */
export const saveEpisode = (work: WorkId, episode: number) =>
  change(Works.save(work.source, work.workId, episode));
export const forgetEpisode = (work: WorkId, episode: number) =>
  change(Works.forget(work.source, work.workId, episode));
/**
 * Saves every episode; `savingOf` tells how far it is, and of those the site did not give. False
 * when it was stopped.
 */
export const saveWork = async (work: WorkId): Promise<boolean> =>
  !(await change(Works.saveAll(work.source, work.workId, apply))).stopped;
/** What is saved stays. */
export const stopSaving = (work: WorkId): void => apply(Works.stopSaving(work.source, work.workId));

/** Gets an episode to read, set as `setting` says, and what is not known of its work. */
export async function openEpisode(
  work: WorkId,
  episode: number,
  setting: TextSetting | null,
): Promise<Opened> {
  const known = untracked(() => workOf(work))?.episodes.some((it) => it.index === episode);
  const { isOfflineMode } = untracked(settings);
  const opened = await Reader.open(
    work.source,
    work.workId,
    episode,
    isOfflineMode,
    !known,
    setting,
  );
  if (opened.work) apply({ works: [opened.work] });
  return opened;
}
/** How large an open episode is, set like this. */
export const extentOf = (work: WorkId, episode: number, setting: TextSetting): Extent | null =>
  Reader.extent(work.source, work.workId, episode, setting) ?? null;
/** An open episode as it is read out. */
export const spokenOf = (work: WorkId, episode: number): string =>
  Reader.spoken(work.source, work.workId, episode);
/** How many characters an open episode's body has, ruby readings aside. */
export const charCountOf = (work: WorkId, episode: number): number =>
  Reader.count(work.source, work.workId, episode);

// ------------------------------------------------ what only the page that asks shows

export const ranking = (input: RankingInput, pages: number): Promise<Listed> =>
  Works.ranking(input, pages);
export const search = (query: SearchInput, page: number): Promise<Listed> =>
  Works.search(query, page);
export const searchLibrary = (word: string): Promise<Novel[]> => Works.searchLibrary(word);
export const worksBy = (userId: number): Promise<Novel[]> => Works.author(userId);
export const blogBy = (userId: number): Promise<AuthorBlogList> => Works.authorBlog(userId);
export const blogPostBy = (userId: number, key: string): Promise<AuthorBlogPost> =>
  Works.authorBlogPost(userId, key);
export const bookmarksBy = (userId: number): Promise<AuthorBookmarks> =>
  Works.authorBookmarks(userId);
export type { AuthorBlog, AuthorBlogList, AuthorBlogPost, AuthorBookmarks };
export const stats = (): Promise<Stats> => Works.stats();

function backupName(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `novelty_backup_${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}_v23.db`;
}
/** Where the copy is; null when the user saved none. */
export const backUp = async (): Promise<string | null> =>
  (await Works.backUp(backupName())) ?? null;
/** False when the user picked no copy. */
export async function restore(): Promise<boolean> {
  const changes = await Works.restore();
  if (!changes) return false;
  batch(() => {
    works.set({});
    apply(changes);
  });
  return true;
}
