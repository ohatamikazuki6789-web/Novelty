import {
  announce,
  cleanup,
  Clipboard,
  computed,
  effect,
  reduceMotion,
  safeAreaInsets,
  screenReaderEnabled,
  signal,
  untracked,
  type ScrollRef,
  windowSize,
  type Signal,
} from "nsh";
import {
  color,
  Button,
  duration,
  episodeBand,
  flex1,
  IconButton,
  Inset,
  type Layout,
  over,
  readerBar,
  readerColors,
  readerGround,
  row,
  screen,
  Scroll,
  siteColor,
  space,
  Txt,
  View,
} from "novelty-ui";
import * as data from "../data";
import { AppPage } from "../components/AppPage";
import { EpisodeRow } from "../components/EpisodeRow";
import { ReaderToc } from "../components/ReaderToc";
import { EpisodeSheet, settingIn, type Sheet, type SheetControl } from "../components/EpisodeSheet";
import {
  addToLibrary,
  charCountOf,
  episodeKey,
  knowWork,
  leaveAt,
  moreContents,
  neighborOf,
  leftIn,
  nav,
  openEpisode,
  recordReading,
  refreshWork,
  removeFromLibrary,
  settings,
  titleKey,
  workOf,
  type Place,
} from "../store";

const buttons = { ...row, gap: space.sm } satisfies Layout;
/** The room above a column of episodes, for the way back to the one before. */
const FLOW_HEAD = space.lg + space.md * 2;
/** Above the screen while it is not asked for. */
const slid = (shown: boolean): Layout => ({
  pointerEvents: shown ? "auto" : "none",
  translate: [0, shown ? "0%" : "-100%"],
  transitionProperty: "transform",
  transitionDuration: reduceMotion() ? 0 : duration.fast,
  transitionTimingFunction: "ease-out",
});

/** The room for text on the papers, as it was last: an episode is set for it before one is there. */
const room = signal({ width: 0, height: 0 });

/** So many episodes either way of one asked for are kept: fewer than Rust has the texts of. */
const KEPT = 24;

export function ReaderPage(props: {
  source: data.Source;
  workId: string;
  episode: number;
  place?: Place;
}) {
  const episode = signal(props.episode);
  const bar = signal(false);
  const toc = signal(false);
  const leaving = signal(false);
  const sr = screenReaderEnabled;
  const insets = safeAreaInsets();
  /**
   * The status bar adds to the inset while it shows, over the paper: the paper keeps the least there
   * was at this width, so that no line moves for it, and the bar the most.
   */
  let top = { width: 0, least: 0, most: 0 };
  const tops = computed(() => {
    const { width } = windowSize();
    const inset = insets().top;
    top =
      width === top.width && !sr()
        ? { width, least: Math.min(top.least, inset), most: Math.max(top.most, inset) }
        : { width, least: inset, most: inset };
    return top;
  });

  const work = () => workOf(props);
  const known = (index: number) => work()?.episodes.find((e) => e.index === index);
  const novel = () => work()?.novel ?? null;

  /** The episodes at hand, the neighbors ahead of the finger: one gone back to is there at once. */
  const sheets = signal<Record<number, Sheet | undefined>>({});
  const load = async (index: number) => {
    let sheet: Sheet;
    try {
      const size = room();
      sheet = await openEpisode(props, index, size.width > 0 ? settingIn(size) : null);
    } catch (e) {
      if (!work()) await knowWork(props).catch(() => undefined); // For its name.
      sheet = { error: data.toAppError(e, "本文を読み込めませんでした") };
    }
    sheets.set({ ...sheets(), [index]: sheet });
  };
  const want = (...indexes: number[]) => {
    const fresh = indexes.filter((index) => sheets()[index] === undefined);
    if (fresh.length === 0) return;
    const near = Object.entries(sheets()).filter(
      ([index]) => Math.abs(Number(index) - fresh[0]) <= KEPT,
    );
    const coming = fresh.map((index) => [index, "coming"] as const);
    sheets.set(Object.fromEntries([...near, ...coming]));
    for (const index of fresh) void untracked(() => load(index));
  };
  const retry = (index: number) => {
    sheets.set({ ...sheets(), [index]: "coming" });
    void load(index);
  };
  const current = computed(() => sheets()[episode()]);
  want(props.episode);

  /**
   * Numbers, entries and places are different things: an episode's number is
   * the site's and may skip, the total is how many entries there are, and a
   * place is where an entry stands among them.
   */
  // Never told backwards ("3 / 2話"): entries at hand outnumbering the
  // total told means the total is old, and the entries are the truth.
  const totalEpisodes = () => Math.max(novel()?.generalAllNo ?? 0, work()?.episodes.length ?? 0);
  const placeOf = (index: number) => {
    const at = (work()?.episodes ?? []).findIndex((e) => e.index === index);
    return at >= 0 ? at + 1 : Math.min(index, totalEpisodes() || index);
  };
  /** The greatest number there is, for the row that is swiped along numbers. */
  const lastEpisode = () => Math.max(episode(), work()?.episodes.at(-1)?.index ?? 0);
  /** The contents at hand are not the whole of them yet. */
  const contentsShort = () =>
    totalEpisodes() > 0 && (work()?.episodes.length ?? 0) < totalEpisodes();
  let refreshedAt = -1;
  effect(() => {
    const known = work()?.episodes.length ?? 0;
    const told = novel()?.generalAllNo ?? 0;
    if (known <= told || settings().isOfflineMode || refreshedAt === known) return;
    refreshedAt = known;
    void untracked(() => refreshWork(props)).catch(() => undefined);
  });
  const titleOf = (index: number) => {
    const n = novel();
    if (n?.novelType === 2) return n.title ?? props.workId;
    return data.episodeTitle(index, known(index)?.subtitle);
  };
  const title = () => titleOf(episode());
  /** The next or previous episode there is: numbers may skip. */
  const neighbor = (from: number, delta: 1 | -1): number | null =>
    neighborOf(
      (work()?.episodes ?? []).map((e) => e.index),
      from,
      delta,
      novel()?.generalAllNo ?? null,
    );

  /** How much of each episode is read (0 to 1). An episode opened from its row starts over. */
  // shortcut: a share, not a character, is off by some lines when the text is set anew.
  const reads = new Map<number, Signal<number>>();
  const readOf = (index: number): Signal<number> => {
    const known = reads.get(index);
    if (known) return known;
    const read = signal(
      index === props.episode && props.place !== undefined ? leftIn(props, index) : 0,
    );
    reads.set(index, read);
    return read;
  };
  effect(() => leaveAt(props, episode(), readOf(episode())()));

  // Once it is there to be read, it is in the history, and the next one is on its way.
  effect(() => {
    const sheet = current();
    if (typeof sheet !== "object") return;
    untracked(() => {
      const index = episode();
      const next = neighbor(index, 1);
      if (next !== null) want(next);
      if ("error" in sheet) return;
      if (sr() && !sheet.empty) announce(title());
      if (settings().isIncognito) return;
      recordReading(props, index).catch((e: unknown) => console.log("history failed", e));
    });
  });

  const turnTo = (wanted: number) => {
    // A number the contents skip is not an episode: land on the next one
    // there is, in the way the finger was going.
    const known = (work()?.episodes ?? []).map((e) => e.index);
    const index =
      known.length > 0 && !known.includes(wanted)
        ? (neighbor(wanted - (wanted > episode() ? 1 : 0), wanted > episode() ? 1 : -1) ?? wanted)
        : wanted;
    want(index);
    const before = neighbor(index, -1);
    if (index < episode() && before !== null) want(before); // Who goes back may go on back.
    announce(titleOf(index));
    episode.set(index);
  };
  const canPrev = () => work() !== undefined && neighbor(episode(), -1) !== null;
  const canNext = () => neighbor(episode(), 1) !== null;
  // A neighbor not in the contents at hand is not invented by adding one:
  // the next part of the contents is asked for, and then it is decided.
  let askedAt = -1;
  const contentsState = signal<"idle" | "loading" | "failed">("idle");
  const loadContents = async () => {
    if (contentsState() === "loading") return;
    contentsState.set("loading");
    try {
      await moreContents(props);
      contentsState.set("idle");
    } catch {
      // Not silent, and not stuck: the button below asks again.
      askedAt = -1;
      contentsState.set("failed");
      announce("目次の続きを読み込めませんでした");
    }
  };
  effect(() => {
    const known = work()?.episodes.length ?? 0;
    if (!contentsShort() || settings().isOfflineMode) return;
    // Only when the way on (or back, truly missing) is not at hand:
    // reading the first episode must not chain-fetch the whole contents
    // just because there is no episode before it.
    const indexes = (work()?.episodes ?? []).map((e) => e.index);
    const nextMissing = neighbor(episode(), 1) === null;
    const prevMissing =
      neighbor(episode(), -1) === null &&
      episode() > 1 &&
      indexes.length > 0 &&
      Math.min(...indexes) === episode();
    if (!nextMissing && !prevMissing) return;
    if (askedAt === known || contentsState() === "failed") return;
    askedAt = known;
    void untracked(loadContents);
  });
  const move = (delta: 1 | -1) => {
    const target = neighbor(episode(), delta);
    if (target === null) return;
    if (snap()) {
      goEpisode(target, delta < 0);
      return;
    }
    if (!flow()) {
      turnTo(target);
      return;
    }
    if (!range().includes(target)) {
      range.set([target]);
      blocks.clear();
      restored = true;
      want(target);
    }
    episode.set(target);
    announce(titleOf(target));
    if (blocks.has(target))
      flowScroll?.scrollTo({
        y: Math.max(0, yOf(target) - clearance()),
        animated: !reduceMotion(),
      });
  };

  /** Scrolling down goes on into the next episode: a column of them, set horizontally. */
  const flow = () => settings().isContinuousScroll && !sr();
  /** Episodes are always parted: the scroll stops at the end of one, and a strong pull goes on. */
  const snap = () => flow();
  let pendingAtEnd = false;
  /** An episode jumped to (not flowed into) still lands on its head, title showing. */
  let pendingAtHead = false;
  /** A parted-episode change is flowing: no second pull until it settles. */
  let transitioning = false;
  /** A destination chosen (from the contents) while a parted change flows: gone to once it lands. */
  let queuedGo: { target: number; atEnd: boolean } | null = null;
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  let watchdogTimer: ReturnType<typeof setTimeout> | undefined;
  /** A parted change that never lands must not lock the pull for good. */
  const endTransition = () => {
    transitioning = false;
    queuedGo = null;
    pendingNextFlow = null;
    pendingPrevFlow = null;
    clearTimeout(settleTimer);
    clearTimeout(watchdogTimer);
  };
  /** After a parted change lands, go where was chosen while it flowed, if anywhere. */
  const runQueuedGo = (landed: number) => {
    const queued = queuedGo;
    queuedGo = null;
    if (queued && queued.target !== landed) goEpisode(queued.target, queued.atEnd);
  };
  cleanup(endTransition);
  /**
   * Parted episodes change as one unbroken scroll: the next episode is joined
   * under this one (the previous above it), the scroll flows across the band
   * to it, and only then is the old episode let go, at the same offset.
   */
  const goEpisode = (target: number, atEnd: boolean) => {
    const from = episode();
    const joined =
      flow() &&
      !reduceMotion() &&
      neighbor(from, target > from ? 1 : -1) === target &&
      blocks.has(from);
    if (!joined || transitioning) {
      if (transitioning) {
        queuedGo = { target, atEnd };
        return;
      }
      pendingAtEnd = atEnd;
      pendingAtHead = !atEnd;
      range.set([target]);
      blocks.clear();
      restored = true;
      want(target);
      const after = neighbor(target, 1);
      if (after !== null) want(after);
      episode.set(target);
      announce(titleOf(target));
      if (!atEnd)
        requestAnimationFrame(() =>
          flowScroll?.scrollTo({ y: headOffsetFor(target), animated: false }),
        );
      return;
    }
    transitioning = true;
    // Safety valve: if the target never lays out (load or layout failure), land on it
    // alone and free the pull instead of locking it forever.
    clearTimeout(watchdogTimer);
    watchdogTimer = setTimeout(() => {
      if (!transitioning || episode() !== target) return;
      const queued = queuedGo;
      endTransition();
      queuedGo = queued;
      range.set([target]);
      // Measured once the episode alone has laid out, tail room and all.
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          flowScroll?.scrollTo({
            y: atEnd
              ? Math.max(
                  0,
                  headerHeightFor(target) + (blocks.get(target)?.height ?? 0) - room().height,
                )
              : headOffsetFor(target),
            animated: false,
          });
          runQueuedGo(target);
        }),
      );
    }, 5000);
    want(target);
    const after = neighbor(target, 1);
    if (after !== null) want(after);
    episode.set(target);
    announce(titleOf(target));
    const settle = (joinedOffset: number, finalOffset: () => number) => {
      // Started only once the flowing scroll has actually begun (see flowOn/flowBack):
      // a slow load must not let this fire first and strand the late flow.
      clearTimeout(settleTimer);
      settleTimer = setTimeout(() => {
        clearTimeout(watchdogTimer);
        transitioning = false;
        pendingNextFlow = null;
        pendingPrevFlow = null;
        if (episode() !== target) {
          queuedGo = null;
          return;
        }
        // Stop the flowing scroll where it was headed before the old episode is let go:
        // left running, it carries on to that offset in the new, shorter column and
        // lands past the episode's head, in the middle of the body.
        flowScroll?.scrollTo({ y: joinedOffset, animated: false });
        range.set([target]);
        // Same place on the paper, now that the old episode is gone. The offset is
        // worked out now, from the band this episode actually has.
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            flowScroll?.scrollTo({ y: finalOffset(), animated: false });
            runQueuedGo(target);
          }),
        );
      }, 700);
    };
    if (!atEnd) {
      // Next: join it below and flow across the band to its head, clear of
      // the top bar. Where its head stands is worked out once the joined
      // column has laid out: joining takes the tail room off the episode
      // above (only the last in the column keeps it, so the last line can
      // always scroll clear of the bottom bar), and a height measured
      // before that overshoots the head by the room taken off.
      range.set([from, target]);
      const flowOn = () => {
        requestAnimationFrame(() => {
          const targetY = Math.max(
            0,
            headerHeightFor(from) + (blocks.get(from)?.height ?? 0) - clearance(),
          );
          flowScroll?.scrollTo({ y: targetY, animated: true });
          settle(targetY, () => headOffsetFor(target));
        });
      };
      // Flow once the next episode is laid out, or the scroll stops short of it.
      if (blocks.has(target)) flowOn();
      else pendingNextFlow = flowOn;
    } else {
      // Previous: join it above; once laid out, flow back up to its end.
      prepending = target;
      pendingPrevFlow = () => {
        const height = blocks.get(target)?.height ?? 0;
        // The column still starts with the top bar's room, first episode
        // or not: only the way-back band is missing there. Leaving the
        // room out stops the flow that much above the episode's end.
        const endY = Math.max(0, headerHeightFor(target) + height - room().height);
        requestAnimationFrame(() => flowScroll?.scrollTo({ y: endY, animated: true }));
        // Landed on alone, the episode is the last in the column again
        // and its tail room is back: the resting place is measured then,
        // from the height it actually has, so the last line stands clear
        // of the bottom bar instead of under it.
        settle(endY, () =>
          Math.max(0, headerHeightFor(target) + (blocks.get(target)?.height ?? 0) - room().height),
        );
      };
      range.set([target, from]);
    }
  };
  /** Runs once the previous episode, joined above, has its height. */
  let pendingPrevFlow: (() => void) | null = null;
  let pendingNextFlow: (() => void) | null = null;
  const range = signal<number[]>([props.episode]);
  /**
   * The band's own height, kept while it is not shown (the first episode has none): where an
   * episode landed on starts depends on the band it will have, not the one on screen now.
   */
  const bandHeight = signal(FLOW_HEAD);
  /** The measured height of the top bar: an episode arrived at starts below it, not under it. */
  const barHeight = signal(0);
  const clearance = () => barHeight() || tops().most + space.md * 2 + space.xl + space.md;
  /**
   * Where the first episode in the column stands: the top bar's room, and
   * the way-back band over it when there is an episode before. The two are
   * kept apart, so going back to the first episode does not lose the room.
   */
  const headerHeightFor = (first: number) => clearance() + (first > 1 ? bandHeight() : 0);
  /** The measured height of the bottom bar, and the room left after the last line:
   * more than the bar, so with the bars left showing the last line still
   * scrolls clear of it. The room is paper-colored, never a white band. */
  const bottomBarHeight = signal(0);
  const tailClearance = () => (bottomBarHeight() || insets().bottom + space.xl * 3) + space.xl;
  /** Scroll offset that puts an episode's head (color band and title) just below the top bar.
   * The column starts with clearance() of room for the top bar, so it is added back. */
  const headOffsetFor = (index: number) => (index > 1 ? bandHeight() : 0);
  /** How far the whole column (body and edge band together) is pulled, with resistance. */
  const pullStretch = signal(0);
  const blocks = new Map<number, { height: number }>();
  /** Where a block starts: the heights of those before it (the button above shifts all alike). */
  const yOf = (index: number) =>
    headerHeightFor(range()[0] ?? index) +
    range()
      .slice(0, range().indexOf(index))
      .reduce((sum, before) => sum + (blocks.get(before)?.height ?? 0), 0);
  let flowScroll: ScrollRef | undefined;
  let flowOffset = 0;
  let restored = false;
  let prepending: number | null = null;
  const flowAppend = () => {
    if (snap()) return;
    const end = range().at(-1) ?? episode();
    const next = neighbor(end, 1);
    if (next === null) return;
    range.set([...range(), next]);
    want(next);
    const after = neighbor(next, 1);
    if (after !== null) want(after); // The one after is on its way before it is reached.
  };
  const flowPrepend = () => {
    if (snap()) {
      const before = neighbor(episode(), -1);
      if (before !== null) goEpisode(before, true);
      return;
    }
    const start = range()[0];
    if (start === undefined) return;
    const before = neighbor(start, -1);
    if (before === null) return;
    prepending = before;
    range.set([before, ...range()]);
    want(before);
  };
  const flowScrolled = (offset: number) => {
    flowOffset = offset;
    const view = room().height;
    if (view <= 0) return;
    const laid = range()
      .filter((index) => blocks.has(index))
      .map((index) => [index, { y: yOf(index), height: blocks.get(index)?.height ?? 0 }] as const);
    const here = [...laid].reverse().find(([, block]) => block.y <= offset + view / 2);
    if (here) {
      const [index, block] = here;
      // While a parted change flows, the old episode is still under the middle:
      // letting it take the episode back would cancel the settle and strand the scroll.
      if (index !== episode() && !transitioning) {
        episode.set(index);
        announce(titleOf(index));
      }
      const passed = (offset + view - block.y) / Math.max(1, block.height);
      readOf(index).set(Math.max(0, Math.min(1, passed)));
    }
    const bottom = laid.reduce((most, [, block]) => Math.max(most, block.y + block.height), 0);
    if (bottom > 0 && offset + view > bottom - view * 1.5) flowAppend();
  };
  const flowBlock = (index: number, height: number) => {
    blocks.set(index, { height });
    if (snap() && index === episode() && pendingAtEnd) {
      pendingAtEnd = false;
      flowScroll?.scrollTo({
        y: Math.max(0, yOf(index) + height - room().height),
        animated: false,
      });
    }
    if (index === episode() && pendingAtHead) {
      pendingAtHead = false;
      flowScroll?.scrollTo({ y: headOffsetFor(index), animated: false });
    }
    if (pendingNextFlow && index === episode()) {
      const flowOn = pendingNextFlow;
      pendingNextFlow = null;
      flowOn();
    }
    if (prepending === index) {
      prepending = null;
      flowScroll?.scrollTo({ y: flowOffset + height, animated: false });
      if (pendingPrevFlow) {
        const flowBack = pendingPrevFlow;
        pendingPrevFlow = null;
        flowBack();
      }
    }
    if (!restored && index === props.episode && height > room().height) {
      restored = true;
      const read = untracked(readOf(index));
      if (read > 0)
        flowScroll?.scrollTo({
          y: Math.max(0, yOf(index) + read * height - room().height),
          animated: false,
        });
    }
  };

  const controls = new Map<number, SheetControl>();
  const turnPage = (delta: 1 | -1) => controls.get(episode())?.turnPage(delta);

  let touch = { x: 0, y: 0, moved: false };
  let pulled = false;
  /** Where the finger was when this stroke first reached an edge: only pulling past it counts. */
  let edgeY: number | null = null;
  const PULL = 220;
  /**
   * At the end of a parted episode, a strong pull up goes on; at its head, a pull down goes back.
   * A light scroll or inertia reaching the edge does nothing: the finger must travel PULL further
   * while already at the edge, in one stroke.
   */
  /** Past the threshold: the change flows when the finger lets go. */
  let pendingGo: { target: number; atEnd: boolean } | null = null;
  const pull = (pageY: number) => {
    if (!snap() || pulled || transitioning || toc()) return;
    const view = room().height;
    const bottom = yOf(episode()) + (blocks.get(episode())?.height ?? 0);
    const maxOffset = Math.max(0, bottom - view);
    const atEnd = flowOffset >= maxOffset - 4;
    const atHead = flowOffset <= 4;
    if (!atEnd && !atHead) {
      edgeY = null;
      return;
    }
    if (edgeY === null) {
      edgeY = pageY;
      return;
    }
    const dy = pageY - edgeY;
    // Elastic resistance: body and band follow together at a third of the finger, capped.
    pullStretch.set(Math.max(-72, Math.min(72, dy / 3)));
    const next = neighbor(episode(), 1);
    const before = neighbor(episode(), -1);
    if (atEnd && dy < -PULL && next !== null) {
      pulled = true;
      pendingGo = { target: next, atEnd: false };
    } else if (atHead && dy > PULL && before !== null) {
      pulled = true;
      pendingGo = { target: before, atEnd: true };
    }
  };
  /**
   * The middle shows the bar. The sides go to the previous or next episode
   * (left and right), or turn the page in vertical page-flip, where reading
   * runs right to left. With edge taps off, the sides do nothing and only
   * the middle tap is left.
   */
  const tap = (x: number, width: number) => {
    if (sr() || width <= 0 || touch.moved) return;
    const side = Math.sign(Math.trunc((x / width - 0.5) / 0.2)) as -1 | 0 | 1;
    if (side === 0) bar.set(!bar());
    else if (!settings().isEdgeTapMove) return;
    else if (!settings().isVertical || flow()) move(side);
    else if (settings().isPageFlip) turnPage(side === 1 ? -1 : 1);
  };

  const ACTIONS: Record<string, () => void> = {
    previousPage: () => turnPage(-1),
    nextPage: () => turnPage(1),
    previousEpisode: () => move(-1),
    nextEpisode: () => move(1),
    toggleChrome: () => bar.set(!bar()),
  };
  const actions = [
    { name: "previousPage", label: "前のページ" },
    { name: "nextPage", label: "次のページ" },
    { name: "previousEpisode", label: "前の話" },
    { name: "nextEpisode", label: "次の話" },
    { name: "toggleChrome", label: "操作バーの表示を切り替える" },
  ];

  /** Names the paper for tests: the work's title, or the row of the episode it opened from. */
  const paperKey = () =>
    props.place === undefined ? episodeKey(props, episode()) : titleKey(props, props.place);

  const inLibrary = () => work()?.inLibrary === true;
  const toggleLibrary = () => {
    void (inLibrary() ? removeFromLibrary(props, false) : addToLibrary(props)).catch((e: unknown) =>
      console.log("library failed", e),
    );
  };
  const shareWork = async () => {
    const url = data.buildWorkUrl(props.source, props.workId, novel()?.siteUrl);
    try {
      await Clipboard.writeText(url);
      announce(`リンクをコピーしました ${url}`);
    } catch {
      announce("リンクをコピーできませんでした");
    }
  };
  const charCount = computed(() => {
    try {
      return charCountOf(props, episode());
    } catch {
      return 0;
    }
  });
  const workTitle = () => novel()?.title ?? props.workId;
  const paper = () => readerColors(settings().readerBackground);
  const paperBg = () => paper()?.bg ?? color.bg();
  const inkTone = (): "readerInk" | "readerPaperInk" | "default" => {
    if (settings().readerBackground === "black") return "readerPaperInk";
    if (paper()) return "readerInk";
    return "default";
  };
  const mutedTone = (): "readerMuted" | "readerPaperMuted" | "muted" => {
    if (settings().readerBackground === "black") return "readerPaperMuted";
    if (paper()) return "readerMuted";
    return "muted";
  };
  const accentTone = (): "readerAccent" | "readerPaperAccent" | "accent" => {
    if (settings().readerBackground === "black") return "readerPaperAccent";
    if (paper()) return "readerAccent";
    return "accent";
  };
  const updatedLabel = () => {
    const raw = novel()?.novelUpdatedAt;
    if (!raw) return "";
    const d = new Date(raw.replace(" ", "T"));
    return Number.isNaN(d.getTime())
      ? ""
      : ` ・ ${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日更新`;
  };

  const footer = () => (
    <Inset>
      <View style={buttons}>
        <Button
          label="前の話"
          variant="secondary"
          onPaper
          tone={inkTone()}
          disabled={!canPrev()}
          onPress={() => move(-1)}
          style={flex1}
        />
        <Button
          label="次の話"
          variant="secondary"
          onPaper
          tone={inkTone()}
          disabled={!canNext()}
          onPress={() => move(1)}
          style={flex1}
        />
        <Button
          label="設定"
          variant="secondary"
          onPaper
          tone={inkTone()}
          onPress={() => nav.push({ name: "reader-settings" })}
          style={flex1}
        />
        <Button
          label="閉じる"
          variant="secondary"
          onPaper
          tone={inkTone()}
          onPress={() => nav.pop()}
          style={flex1}
        />
      </View>
    </Inset>
  );

  /**
   * An episode's head, as Kakuyomu shows it: much room, a small band of the site's color,
   * the title in the middle, and room again before the body. The first episode also
   * carries the work's title and writer.
   */
  const episodeHead = (index: number) => (
    <View style={readerGround(paperBg())}>
      <View style={{ height: space.xl * 3 }} />
      <View
        style={{
          alignItems: "center",
          paddingLeft: space.lg,
          paddingRight: space.lg,
          gap: space.md,
        }}
      >
        <View
          style={{
            width: space.xl * 2,
            height: space.sm,
            alignSelf: "center",
            backgroundColor: siteColor(props.source),
          }}
        />
        <If when={index === 1}>
          <Txt
            role="header"
            accessibilityLevel={1}
            kind="headline"
            tone={inkTone()}
            strong={settings().readerWeight !== "standard"}
            lines={2}
          >
            {workTitle()}
          </Txt>
          <Txt tone={mutedTone()}>{novel()?.writer ?? ""}</Txt>
          <View style={{ height: space.xl * 2 }} />
        </If>
        <Txt
          role="header"
          accessibilityLevel={2}
          kind="title"
          tone={inkTone()}
          strong={settings().readerWeight !== "standard"}
          lines={2}
        >
          {titleOf(index)}
        </Txt>
      </View>
      <View style={{ height: space.xl * 2 }} />
    </View>
  );

  const serialWord = () => {
    const n = novel();
    if (n?.novelType === 2) return "短編";
    return n?.end === 1 ? "連載中" : "完結済";
  };
  const openDetail = () => {
    toc.set(false);
    nav.push({
      name: "detail",
      source: props.source,
      workId: props.workId,
      title: workTitle(),
      place: props.place ?? "library",
    });
  };

  return (
    <AppPage
      title={title()}
      headerVisible={false}
      statusBarHidden={!bar() && !sr() && !leaving()}
      // The bar comes back as the page starts to leave: later, the page below would jump.
      onTransitionStart={({ closing }) => leaving.set(closing)}
      onGestureCancel={() => leaving.set(false)}
    >
      <View
        testID={paperKey()}
        style={[screen(), readerGround(paperBg())]}
        onTouchStartCapture={(e) => {
          touch = { x: e.pageX, y: e.pageY, moved: false };
          pulled = false;
          pendingGo = null;
          edgeY = null;
          pullStretch.set(0);
        }}
        onTouchMoveCapture={(e) => {
          if (Math.hypot(e.pageX - touch.x, e.pageY - touch.y) > 8) touch.moved = true;
          pull(e.pageY);
        }}
        onTouchEndCapture={() => {
          edgeY = null;
          pullStretch.set(0);
          if (pendingGo) {
            const go = pendingGo;
            pendingGo = null;
            goEpisode(go.target, go.atEnd);
          }
        }}
        onTouchCancelCapture={() => {
          edgeY = null;
          pendingGo = null;
          pullStretch.set(0);
        }}
      >
        <If when={flow()}>
          <Scroll
            ref={(it: ScrollRef) => {
              flowScroll = it;
            }}
            style={[
              flex1,
              readerBar(paperBg()),
              {
                // The pull moves the whole column: the edge band stays joined to the body.
                translate: [0, pullStretch()],
                transitionProperty: "transform",
                transitionDuration: reduceMotion() || pullStretch() !== 0 ? 0 : 420,
                transitionTimingFunction: "cubic-bezier(0.34, 1.56, 0.64, 1)",
              },
            ]}
            onLayout={({ bounds: { size } }) => {
              if (size.width !== room().width || size.height !== room().height) room.set(size);
            }}
            onScroll={(e) => flowScrolled(e.offset.y)}
          >
            <View style={readerGround(paperBg())}>
              <View style={{ height: clearance() }} />
              <If when={(range()[0] ?? 1) > 1}>
                <View
                  style={[episodeBand(), readerGround(paperBg())]}
                  onLayout={({ bounds }) => {
                    if (bounds.size.height > 0 && bounds.size.height !== bandHeight())
                      bandHeight.set(bounds.size.height);
                  }}
                >
                  <Inset>
                    <Txt kind="small" tone={accentTone()} strong>
                      前のエピソード ↑
                    </Txt>
                    <If when={snap()}>
                      <Txt tone={mutedTone()}>強く下に引っ張ると前の話へ戻ります</Txt>
                    </If>
                    <Button
                      label="前の話を表示"
                      variant="secondary"
                      onPaper
                      tone={inkTone()}
                      onPress={flowPrepend}
                    />
                  </Inset>
                </View>
              </If>
            </View>
            <Each of={range()} key={(index) => index}>
              {(index) => (
                <View
                  style={[{ alignSelf: "stretch", width: "100%" }, readerGround(paperBg())]}
                  onLayout={({ bounds }) => flowBlock(index(), bounds.size.height)}
                >
                  {episodeHead(index())}
                  <EpisodeSheet
                    title={titleOf(index())}
                    work={props}
                    episode={index()}
                    sheet={sheets()[index()]}
                    onRetry={() => retry(index())}
                    read={readOf(index())}
                    top={tops().least}
                    room={room}
                    numbered={false}
                    actions={actions}
                    onAction={(name) => ACTIONS[name]?.()}
                    onTap={tap}
                    control={(control) => controls.set(index(), control)}
                    footer={footer}
                    flow
                    tail={index() === range().at(-1) ? tailClearance() : 0}
                  />
                  <If when={neighbor(index(), 1) !== null}>
                    <View style={[episodeBand(), readerGround(paperBg())]}>
                      <Inset>
                        <Txt kind="small" tone={accentTone()} strong>
                          次のエピソード ↓
                        </Txt>
                        <Txt kind="title" tone={inkTone()}>
                          {titleOf(neighbor(index(), 1) ?? index())}
                        </Txt>
                        <If when={snap()}>
                          <Txt tone={mutedTone()}>強く上に引っ張ると次の話へ進みます</Txt>
                          <Button
                            label="次の話へ"
                            variant="secondary"
                            onPaper
                            tone={inkTone()}
                            onPress={() => {
                              const next = neighbor(index(), 1);
                              if (next !== null) goEpisode(next, false);
                            }}
                          />
                        </If>
                      </Inset>
                    </View>
                  </If>
                </View>
              )}
            </Each>
            <If
              when={
                totalEpisodes() > 0 &&
                !contentsShort() &&
                neighbor(range().at(-1) ?? episode(), 1) === null
              }
            >
              <Inset>
                <Txt tone={mutedTone()}>ここまでが最新の話です。</Txt>
              </Inset>
              {footer()}
            </If>
          </Scroll>
        </If>
        <If when={!flow()}>
          <EpisodeRow
            episode={episode()}
            last={lastEpisode()}
            axis={settings().isVertical ? "y" : "x"}
            still={sr()}
            top={tops().least}
            titleOf={titleOf}
            onTurn={turnTo}
            onLook={(indexes) => want(...indexes)}
            onStack={() => bar.set(false)}
          >
            {(index) => (
              <EpisodeSheet
                title={titleOf(index)}
                work={props}
                episode={index}
                sheet={sheets()[index]}
                onRetry={() => retry(index)}
                read={readOf(index)}
                top={tops().least}
                room={room}
                numbered={bar()}
                actions={actions}
                onAction={(name) => ACTIONS[name]?.()}
                onTap={tap}
                control={(control) => controls.set(index, control)}
                footer={footer}
                tail={tailClearance()}
                headRoom={clearance()}
                head={() => episodeHead(index)}
              />
            )}
          </EpisodeRow>
        </If>
        <If when={!sr()}>
          <View
            style={[over(tops().most), readerBar(paperBg()), slid(bar())]}
            onLayout={({ bounds }) => {
              if (bounds.size.height !== barHeight()) barHeight.set(bounds.size.height);
            }}
            accessibilityElementsHidden={!bar()}
            importantForAccessibility={bar() ? "auto" : "no-hide-descendants"}
          >
            <Inset>
              <View style={{ ...row, justifyContent: "space-between" }}>
                <View style={{ ...row, gap: space.lg }}>
                  <IconButton
                    tone={inkTone()}
                    icon={inLibrary() ? "bookmarkSimpleFill" : "bookmarkSimple"}
                    label={inLibrary() ? "ライブラリから外す" : "ライブラリに追加"}
                    onPress={toggleLibrary}
                  />
                  <View
                    accessibilityLabel="本文の表示設定"
                    role="button"
                    style={[
                      // Paper color only: readerGround is width 100%, which stretched this
                      // button across the bar and pushed share to the right.
                      readerBar(paperBg()),
                      {
                        flexDirection: "row",
                        // Centered on the icons' line: baseline left the pair floating above it,
                        // and taller than the 48dp buttons beside it.
                        alignItems: "center",
                        gap: space.xs,
                        paddingLeft: space.sm,
                        paddingRight: space.sm,
                        height: space.xl + space.md,
                        justifyContent: "center",
                      },
                    ]}
                    onPress={() => nav.push({ name: "reader-settings" })}
                  >
                    <Txt kind="small" tone={inkTone()}>
                      あ
                    </Txt>
                    <Txt kind="title" tone={inkTone()}>
                      あ
                    </Txt>
                  </View>
                  <IconButton
                    tone={inkTone()}
                    icon="export"
                    label="共有（リンクをコピー）"
                    onPress={shareWork}
                  />
                </View>
                <IconButton tone={inkTone()} icon="x" label="閉じる" onPress={() => nav.pop()} />
              </View>
            </Inset>
          </View>
          <View
            style={[
              readerBar(paperBg()),
              {
                position: "absolute",
                bottom: 0,
                left: 0,
                right: 0,
                paddingBottom: insets().bottom,
                borderTopWidth: 1,
                borderTopColor: paper()?.ink ?? color.fg(),
              },
              {
                pointerEvents: bar() ? "auto" : "none",
                translate: [0, bar() ? "0%" : "100%"],
                transitionProperty: "transform",
                transitionDuration: reduceMotion() ? 0 : duration.fast,
                transitionTimingFunction: "ease-out",
              },
            ]}
            onLayout={({ bounds }) => {
              if (bounds.size.height !== bottomBarHeight()) bottomBarHeight.set(bounds.size.height);
            }}
            accessibilityElementsHidden={!bar()}
            importantForAccessibility={bar() ? "auto" : "no-hide-descendants"}
          >
            <Inset>
              <View style={{ ...row, gap: space.md }}>
                <IconButton
                  tone={inkTone()}
                  icon="listBullets"
                  label="目次"
                  onPress={() => toc.set(true)}
                />
                <View style={flex1}>
                  <Txt lines={1} tone={inkTone()}>
                    {title()}
                  </Txt>
                  <Txt kind="small" tone={mutedTone()} lines={1}>
                    {`${charCount().toLocaleString()}文字 ・ ${placeOf(episode())} / ${totalEpisodes()} 話`}
                  </Txt>
                  <Txt kind="small" tone={mutedTone()} lines={1}>
                    {workTitle()}
                  </Txt>
                </View>
              </View>
            </Inset>
          </View>
        </If>
        <If when={contentsState() === "failed" && !toc()}>
          <View
            style={{
              position: "absolute",
              left: space.lg,
              right: space.lg,
              // Above the bottom bar while it shows; down by the edge
              // while it does not, so it floats over no more text than
              // it must.
              bottom: bar() ? tailClearance() : insets().bottom + space.lg,
              alignItems: "center",
            }}
          >
            <Button
              label="目次の続きを読み込む（再試行）"
              variant="secondary"
              onPaper
              tone={inkTone()}
              onPress={() => void loadContents()}
            />
          </View>
        </If>
        <If when={toc()}>
          <ReaderToc
            top={tops().most}
            paper={settings().readerBackground}
            bg={paperBg()}
            inkTone={inkTone()}
            mutedTone={mutedTone()}
            accentTone={accentTone()}
            workTitle={workTitle()}
            writer={novel()?.writer ?? ""}
            meta={`${serialWord()} 全${totalEpisodes()}話${updatedLabel()}`}
            episodes={work()?.episodes ?? []}
            episode={episode()}
            titleOf={titleOf}
            onClose={() => toc.set(false)}
            onDetail={openDetail}
            onSelect={(index) => {
              toc.set(false);
              if (flow()) goEpisode(index, false);
              else turnTo(index);
            }}
          />
        </If>
      </View>
    </AppPage>
  );
}
