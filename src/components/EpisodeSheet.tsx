import {
  computed,
  reduceMotion,
  safeAreaInsets,
  screenReaderEnabled,
  untracked,
  type JSX,
  type ScrollRef,
  type Signal,
} from "nsh";
import { EpisodeText, type TextSetting } from "novelty-reader";
import {
  Button,
  color,
  EmptyState,
  flex1,
  Inset,
  type Layout,
  Loading,
  middle,
  Pill,
  row,
  Scroll,
  readerColors,
  readerPaper,
  sheet as page,
  space,
  Txt,
  View,
} from "novelty-ui";
import GenEiKoburi from "../../assets/fonts/GenEiKoburiMin6-R.ttf";
import PlexSans from "../../assets/fonts/IBMPlexSansJP-Regular.ttf";
import type { AppError } from "../data";
import { extentOf, nav, settings, spokenOf, type WorkId } from "../store";

/** Room below an episode's text in a column, before the band of the next. */
const FLOW_TAIL = 48;
const paperInk = () => readerColors(settings().readerBackground)?.ink ?? color.fg();
const pair = { ...row, gap: space.sm } satisfies Layout;
const onPaper = {
  pointerEvents: "none",
  position: "absolute",
  alignItems: "center",
} satisfies Layout;

export interface Size {
  width: number;
  height: number;
}

/** An episode on its way, at hand, or not to be had. */
export type Sheet = "coming" | { empty: boolean; outdated: boolean } | { error: AppError };

/** How text is set in a room, a margin in from its edges. */
export const settingIn = ({ width, height }: Size): TextSetting => {
  const { fontSize, lineHeight, isVertical, isRubyEnabled, isPageFlip } = settings();
  return {
    fontSize,
    lineHeight,
    width: Math.max(1, width - 32),
    height: isVertical ? Math.max(1, height - 32) : 0,
    vertical: isVertical,
    ruby: isRubyEnabled,
    paged: isVertical && isPageFlip,
  };
};

/** What a sheet can be asked to do from around it. */
export interface SheetControl {
  turnPage: (delta: 1 | -1) => void;
}

/** One episode on its paper: columns to the left, rows down, or pages. */
export function EpisodeSheet(props: {
  title: string;
  work: WorkId;
  episode: number;
  /** Unset while it is not asked for. */
  sheet: Sheet | undefined;
  onRetry: () => void;
  /** How much of it is read, 0 to 1. */
  read: Signal<number>;
  /** The top of the paper. */
  top: number;
  /** The room for text on any of the sheets: known from one, the next is set before it shows. */
  room: Signal<Size>;
  /** The number of the page shows. */
  numbered: boolean;
  actions: { name: string; label: string }[];
  onAction: (name: string) => void;
  /** `x` is from the paper's left edge. */
  onTap: (x: number, width: number) => void;
  control: (control: SheetControl) => void;
  /** Stays below the text a screen reader reads. */
  footer: () => JSX.Element;
  /** Set in a column of episodes scrolling down: no scroll of its own, always horizontal. */
  flow?: boolean;
  /**
   * The episode's head (color band and title, with room around them), shown at the top of
   * its own scroll when episodes are moved between by a sideways swipe. The first episode's
   * head is taller: the work's title and writer stand there too.
   */
  head?: () => JSX.Element;
  /**
   * Room after the last line, more than the bottom bar is tall, so the
   * bars can stay showing and the last line still scrolls clear of the
   * bottom one. Horizontal text only: vertical columns are set to the
   * room's height and paged by it, and room in the scroll direction
   * there would move every page break and the place read to.
   */
  tail?: number;
  /** Room before the head for the top bar, likewise horizontal only. */
  headRoom?: number;
}) {
  const width = () => props.room().width;
  const height = () => props.room().height;
  const insets = safeAreaInsets();
  const sr = screenReaderEnabled;
  const vertical = () => !props.flow && settings().isVertical;
  const paged = () => !props.flow && settings().isVertical && settings().isPageFlip;
  let scroll: ScrollRef | undefined;

  const opened = () => {
    const { sheet } = props;
    return typeof sheet === "object" && !("error" in sheet) ? sheet : null;
  };
  const error = () => {
    const { sheet } = props;
    return typeof sheet === "object" && "error" in sheet ? sheet.error : null;
  };
  const written = () => opened()?.empty === false;

  const setting = computed(() =>
    props.flow
      ? { ...settingIn(props.room()), height: 0, vertical: false, paged: false }
      : settingIn(props.room()),
  );
  const extent = computed(() =>
    written() && width() > 0 && height() > 0
      ? extentOf(props.work, props.episode, setting())
      : null,
  );
  const pages = () => Math.max(1, extent()?.pages ?? 1);
  const pageAt = computed(() => Math.round(props.read() * (pages() - 1)));

  const screen = () => (vertical() ? width() : height());
  /** Room the head takes at the top of the scroll: fixed, so the scroll's length is known. */
  const headHeight = () =>
    !props.flow && !vertical() && props.head
      ? (props.headRoom ?? 0) +
        space.xl * 7 +
        space.sm +
        space.md +
        (props.episode === 1 ? space.xl * 6 : 0)
      : 0;
  const tailRoom = () => (vertical() ? 0 : Math.max(FLOW_TAIL, props.tail ?? 0));
  const bodyLength = () => {
    if (paged()) return pages() * screen();
    return (
      Math.max(screen(), (vertical() ? (extent()?.width ?? 0) : (extent()?.height ?? 0)) + 32) +
      (props.flow ? 0 : tailRoom())
    );
  };
  const textLength = () => bodyLength() + headHeight();
  const room = () => textLength() - screen();
  const scrolledTo = (offset: number) => {
    const passed = vertical() ? room() - offset : offset;
    props.read.set(Math.max(0, Math.min(1, passed / Math.max(1, room()))));
  };

  props.control({
    turnPage: (delta) => {
      const next = pageAt() + delta;
      if (next < 0 || next >= pages()) return;
      scroll?.scrollTo({ x: room() - next * screen(), animated: !reduceMotion() });
    },
  });

  /** Where the canvas starts: it has the screen before and two after, as a whole episode is too much to draw. */
  const canvasStart = computed(
    () =>
      Math.max(
        0,
        Math.floor(Math.max(0, props.read() * room() - headHeight()) / Math.max(1, screen())) - 1,
      ) * screen(),
  );
  const label = () =>
    paged() ? `${props.title}。ページ ${pageAt() + 1} / ${pages()}` : `${props.title}。本文`;

  const text = () => (
    <View
      style={{
        width: vertical() ? textLength() : "100%",
        height: vertical() ? "100%" : bodyLength(),
        overflow: "hidden",
      }}
    >
      <View
        style={{
          position: "absolute",
          top: vertical() ? 0 : canvasStart(),
          right: vertical() ? canvasStart() : 0,
          width: vertical() ? screen() * 4 : "100%",
          height: vertical() ? "100%" : screen() * 4,
        }}
        accessible
        accessibilityLabel={label()}
        accessibilityActions={props.actions}
        onAccessibilityAction={(e) => props.onAction(e.actionName)}
        onPress={(e) => props.onTap(e.pagePosition.x - insets().left, width())}
      >
        <EpisodeText
          source={props.work.source}
          workId={props.work.workId}
          episode={props.episode}
          setting={setting()}
          start={canvasStart()}
          screen={screen()}
          font={settings().readerFont === "gothic" ? PlexSans : GenEiKoburi}
          weight={
            settings().readerFont === "gothic"
              ? { standard: 400, bold: 500, bolder: 600 }[settings().readerWeight]
              : 400
          }
          embolden={
            settings().readerFont === "gothic"
              ? 0
              : { standard: 0, bold: 0.04, bolder: 0.06 }[settings().readerWeight]
          }
          color={paperInk()}
        />
      </View>
    </View>
  );

  return (
    <View style={props.flow ? { height: textLength() + tailRoom() } : flex1}>
      <If when={props.sheet === "coming"}>
        <View style={middle}>
          <Loading label="本文を読み込み中…" />
        </View>
      </If>
      <If when={error() !== null}>
        <EmptyState
          icon="warningCircle"
          title={error()?.title ?? "本文を読み込めませんでした"}
          description={error()?.message}
          action={
            <View style={pair}>
              <Button label="再試行" variant="secondary" onPress={() => props.onRetry()} />
              <Button label="戻る" variant="secondary" onPress={() => nav.pop()} />
            </View>
          }
        />
      </If>
      <If when={opened()?.empty === true}>
        <EmptyState
          icon="bookOpen"
          title="この話には本文がありません"
          action={<Button label="戻る" variant="secondary" onPress={() => nav.pop()} />}
        />
      </If>
      <If when={written()}>
        <View
          style={
            readerColors(settings().readerBackground)
              ? [
                  page(props.flow ? 0 : props.top),
                  readerPaper(readerColors(settings().readerBackground)?.bg ?? ""),
                ]
              : page(props.flow ? 0 : props.top)
          }
        >
          <If when={props.flow === true && extent() !== null}>
            <View style={{ height: textLength() }}>{text()}</View>
          </If>
          <If when={sr()}>
            <Scroll style={flex1}>
              <Inset>
                <Txt role="header" accessibilityLevel={1} kind="title">
                  {props.title}
                </Txt>
                <Txt>{spokenOf(props.work, props.episode)}</Txt>
              </Inset>
            </Scroll>
            {props.footer()}
          </If>
          <If when={!sr() && props.flow !== true}>
            <View
              style={flex1}
              onLayout={({ bounds: { size } }) => {
                const { width, height } = props.room();
                if (size.width !== width || size.height !== height) props.room.set(size);
              }}
            >
              <If when={vertical() && extent() !== null}>
                <Scroll
                  ref={(it: ScrollRef) => {
                    scroll = it;
                  }}
                  horizontal
                  scrollbar={!paged()}
                  pagingEnabled={paged()}
                  style={flex1}
                  contentOffset={{ x: room() * (1 - untracked(props.read)) }}
                  onScroll={(e) => scrolledTo(e.offset.x)}
                >
                  {text()}
                </Scroll>
              </If>
              <If when={!vertical() && extent() !== null}>
                <Scroll
                  style={flex1}
                  contentOffset={{ y: room() * untracked(props.read) }}
                  onScroll={(e) => scrolledTo(e.offset.y)}
                >
                  <If when={headHeight() > 0}>
                    <View style={{ height: headHeight(), overflow: "hidden" }}>
                      <View style={{ height: props.headRoom ?? 0 }} />
                      {props.head?.()}
                    </View>
                  </If>
                  {text()}
                </Scroll>
              </If>
            </View>
          </If>
          <If when={opened()?.outdated === true}>
            <View
              style={{
                ...onPaper,
                top: insets().top + space.sm,
                left: insets().left + space.sm,
                right: insets().right + space.sm,
              }}
            >
              <Pill role="status" accessibilityLiveRegion="polite">
                最新の本文を読み込めませんでした。保存済みの本文を表示しています。
              </Pill>
            </View>
          </If>
          <If when={!sr() && props.numbered && paged()}>
            <View
              style={{
                ...onPaper,
                bottom: insets().bottom + space.md,
                left: 0,
                right: 0,
              }}
            >
              <Pill>{`${pageAt() + 1} / ${pages()}`}</Pill>
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}
