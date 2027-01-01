//! What the screens lay their own views out with: the sizes of the components, and the looks a view
//! may have that is no component.

import { token } from "nsh";
import * as native from "novelty-ui/native";
import { look, type Layout } from "./host";

export { projected, restAfter, ROW, turnedTo, yielding } from "novelty-ui/native";

export const space = native.space();
export const duration = native.duration();
export const CARD = native.card();
/** After a press, which has no speed to go on with: nothing swings past. */
export const PRESSED = native.pressedSpring();
/** After a throw: one that stops dead feels broken. */
export const THROWN = native.thrownSpring();
const shadow = native.shadow();

/** Read where they are used: they change places in the dark. */
export const color = {
  bg: () => token("background"),
  fg: () => token("foreground"),
};
const line = () => token("border");

export const row = { flexDirection: "row", alignItems: "center" } as const satisfies Layout;
export const flex1 = { flex: 1 } as const satisfies Layout;
/** Fills the page, its content halfway down. */
export const middle = { flex: 1, justifyContent: "center" } as const satisfies Layout;
export const center = { alignItems: "center", justifyContent: "center" } as const satisfies Layout;

export const paper = () => look({ backgroundColor: color.bg() });
export const screen = () => look({ flex: 1, backgroundColor: color.bg() });
/** A screen that is all of the window: clear of what the system shows, with `top` in place of its bar. */
export const sheet = (top?: number) =>
  look({
    flex: 1,
    backgroundColor: color.bg(),
    paddingLeft: "env(safe-area-inset-left)",
    paddingRight: "env(safe-area-inset-right)",
    paddingTop: top ?? "env(safe-area-inset-top)",
    paddingBottom: "env(safe-area-inset-bottom)",
  });
/** What comes over the top of a sheet, and ends in a line: it is paper on paper. */
export const over = (top: number) =>
  look({
    position: "absolute",
    top: 0,
    left: 0,
    right: 0,
    paddingTop: top,
    paddingLeft: "env(safe-area-inset-left)",
    paddingRight: "env(safe-area-inset-right)",
    backgroundColor: color.bg(),
    borderBottomWidth: 1,
    borderBottomColor: line(),
  });
/** What the sheets lie on; `behind` when it is seen between them. */
export const stage = (behind: boolean) =>
  look({
    flex: 1,
    overflow: "hidden",
    backgroundColor: behind ? token("accent") : color.bg(),
  });
/** Where one sheet ends and the next one starts. */
export const edge = (axis: "x" | "y") =>
  look({
    position: "absolute",
    top: axis === "y" ? -1 : 0,
    left: axis === "x" ? -1 : 0,
    ...(axis === "y" ? { right: 0, height: 1 } : { bottom: 0, width: 1 }),
    backgroundColor: line(),
  });
/** A sheet as a card, its `CardHead` over its top. */
export const card = () =>
  look({
    backgroundColor: color.bg(),
    borderWidth: 1,
    borderColor: line(),
    borderRadius: CARD.edge,
    borderCurve: "continuous",
    boxShadow: shadow,
    overflow: "hidden",
  });

/** Accent blue: links, selection, unread badges. */
export const ACCENT = () => token("primary");
export const accentText = () => look({ color: ACCENT() });
/** A thin rule between entries. */
export const divider = () =>
  look({ height: 1, backgroundColor: line(), marginLeft: space.lg, marginRight: space.lg });
/** Outlined badge, as Kakuyomu's unread count. */
export const badge = () =>
  look({
    borderWidth: 1,
    borderColor: ACCENT(),
    borderRadius: 6,
    borderCurve: "continuous",
    paddingLeft: space.sm,
    paddingRight: space.sm,
    paddingTop: 2,
    paddingBottom: 2,
    alignSelf: "flex-start",
  });
/** Filled badge for a work read to the latest episode. */
export const badgeDone = () =>
  look({
    backgroundColor: ACCENT(),
    borderRadius: 6,
    borderCurve: "continuous",
    paddingLeft: space.sm,
    paddingRight: space.sm,
    paddingTop: 2,
    paddingBottom: 2,
    alignSelf: "flex-start",
  });
/** Colored band between episodes / at a work's head. */
export const band = (color: string) =>
  look({ backgroundColor: color, height: 6, alignSelf: "stretch", width: "100%" });
/** A neutral chip for a tag: not a notice, so no accent outline. */
export const tagChip = () =>
  look({
    backgroundColor: token("card"),
    borderWidth: 1,
    borderColor: line(),
    borderRadius: 6,
    borderCurve: "continuous",
    paddingLeft: space.sm,
    paddingRight: space.sm,
    paddingTop: 2,
    paddingBottom: 2,
    alignSelf: "flex-start",
  });
/** The grey box of facts under a work in a list: rounded, bordered all round. */
export const metaBox = () =>
  look({
    alignSelf: "stretch",
    backgroundColor: token("card"),
    borderWidth: 1,
    borderColor: line(),
    borderRadius: 8,
    borderCurve: "continuous",
    paddingLeft: space.md,
    paddingRight: space.md,
    paddingTop: space.md,
    paddingBottom: space.md,
  });
export const episodeBand = () =>
  look({
    alignSelf: "stretch",
    width: "100%",
    backgroundColor: token("card"),
    borderTopWidth: 1,
    borderBottomWidth: 1,
    borderTopColor: line(),
    borderBottomColor: line(),
    paddingTop: space.md,
    paddingBottom: space.md,
  });
/** Reader paper colors. */
export const readerPaper = (hex: string) => look({ flex: 1, backgroundColor: hex });
export const siteColor = (source: string) => token(source);
/** The site's color as a bar at a row's left, as Kakuyomu's my page marks a work. */
export const siteBar = (source: string) =>
  look({
    width: space.xs,
    alignSelf: "stretch",
    backgroundColor: siteColor(source),
    borderRadius: 2,
    borderCurve: "continuous",
  });

/** A band / bar on the reader's paper color. */
export const readerGround = (bg: string) =>
  look({ alignSelf: "stretch", width: "100%", backgroundColor: bg });
export const readerBar = (bg: string) => look({ backgroundColor: bg });
export const readerColors = (name: string): { bg: string; ink: string } | null =>
  name === "system" ? null : { bg: token(`reader-${name}`), ink: token(`reader-${name}-ink`) };
/** The accent as a color on the reader's paper, whatever the app theme. */
export const readerAccentColor = (name: string): string =>
  name === "black" ? token("reader-paper-accent") : name === "system" ? ACCENT() : token("reader-accent");
/** A thin rule on the reader's paper, whatever the app theme. */
export const readerDivider = (name: string) =>
  look({
    height: 1,
    backgroundColor:
      name === "black" ? token("reader-paper-line") : name === "system" ? line() : token("reader-line"),
    marginLeft: space.lg,
    marginRight: space.lg,
  });
