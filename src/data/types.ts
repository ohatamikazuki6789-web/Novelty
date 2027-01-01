export type {
  EpisodeMeta,
  Folder,
  Listed,
  Novel,
  RankingInput,
  SavedWork,
  SearchInput,
  Source,
  Work,
} from "novelty-works";

export interface Settings {
  themeMode: "system" | "light" | "dark";
  fontSize: number;
  lineHeight: number;
  isVertical: boolean;
  isIncognito: boolean;
  isPageFlip: boolean;
  /** Tapping the left or right edge of the paper goes to the previous or
      next episode (in vertical page-flip, it turns the page instead).
      The middle tap that shows the bars works either way. */
  isEdgeTapMove: boolean;
  /** Scrolling down goes on into the next episode, set horizontally. Episodes are parted:
      a strong pull at the end of one goes on to the next, instead of running into it. */
  isContinuousScroll: boolean;
  readerFont: "mincho" | "gothic";
  /** How heavy the letters of an episode are: the mincho has one weight, so it is stroked. */
  readerWeight: "standard" | "bold" | "bolder";
  readerBackground: "system" | "white" | "black" | "kinari";
  isRubyEnabled: boolean;
  isOfflineMode: boolean;
  /** Versions that are not the latest release yet are offered too. */
  isPreview: boolean;
  /** The version the user did not want: it is not offered again by itself. */
  declinedVersion: string;
}
