export type {
  EpisodeMeta,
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
  /** Scrolling down goes on into the next episode, set horizontally. Episodes are parted:
      a strong pull at the end of one goes on to the next, instead of running into it. */
  isContinuousScroll: boolean;
  readerFont: "mincho" | "gothic";
  readerBackground: "system" | "white" | "black" | "kinari";
  isRubyEnabled: boolean;
  isOfflineMode: boolean;
  /** Versions that are not the latest release yet are offered too. */
  isPreview: boolean;
  /** The version the user did not want: it is not offered again by itself. */
  declinedVersion: string;
}
