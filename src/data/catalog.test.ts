import { expect, test } from "nsh/test";
import { readPlaceLabel, unreadCount } from "./catalog";
import type { Novel } from "./types";

// The same cases the unread_count SQL in queries.rs is written to: a
// short story is one, no total is unknown, none or part of the
// contents at hand is unknown (numbers may skip), the whole of it
// counts the entries after the place read to.
const novel = (over: Partial<Novel>): Novel =>
  ({ source: "narou", workId: "n1", ...over }) as Novel;

test("unread count, the same rule as the database", () => {
  expect(unreadCount(novel({ novelType: 2, generalAllNo: null }), null)).toBe(1);
  expect(unreadCount(novel({ novelType: 2, generalAllNo: null }), 1)).toBe(0);
  expect(unreadCount(novel({ generalAllNo: null }), 3)).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 0 }), 3)).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 10 }), null)).toBe(10);
  expect(unreadCount(novel({ generalAllNo: 10 }), 3, [])).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 3 }), 100, [])).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 10 }), 3, [101, 102, 103])).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 3 }), 1, [1, 100, 101])).toBe(2);
  expect(unreadCount(novel({ generalAllNo: 3, unreadCount: null }), 1)).toBeNull();
  expect(unreadCount(novel({ generalAllNo: 3, unreadCount: 2 }), 1)).toBe(2);
  expect(unreadCount(novel({ generalAllNo: 3 }), 1)).toBeNull();
});

test("the place read to, by the contents when they are whole", () => {
  // Numbers 1, 100, 101 with the whole contents at hand: the second
  // episode stands second, whatever its number says.
  expect(readPlaceLabel(novel({ lastEpisodeId: 100, lastEpisodePlace: 2 }))).toBe("第2話まで");
  // No contents, or only part of them: the episode's own number.
  expect(readPlaceLabel(novel({ lastEpisodeId: 100, lastEpisodePlace: null }))).toBe("第100話まで");
  expect(readPlaceLabel(novel({ lastEpisodeId: 100 }))).toBe("第100話まで");
  expect(readPlaceLabel(novel({ lastEpisodeId: null, lastEpisodePlace: null }))).toBe("");
});
