import { expect, test } from "nsh/test";
import { viewedLabel } from "./history";

test("viewedLabel tells how long ago, as Kakuyomu's my page does", () => {
  const now = Date.parse("2027-01-01T19:30:00+09:00");
  expect(viewedLabel(now - 30_000, now)).toBe("たった今閲覧");
  expect(viewedLabel(now - 5 * 60_000, now)).toBe("5分前閲覧");
  expect(viewedLabel(now - 8 * 3_600_000, now)).toBe("8時間前閲覧");
  expect(viewedLabel(now - 3 * 86_400_000, now)).toBe("3日前閲覧");
  expect(viewedLabel(null, now)).toBe("");
  expect(viewedLabel(undefined, now)).toBe("");
});
