import { expect, test } from "nsh/test";
import { unreadCount } from "./catalog";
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
