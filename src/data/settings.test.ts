import { expect, test } from "nsh/test";
import { validatedSettings } from "./settings";

test("edge taps move between episodes unless turned off", () => {
  // Nothing saved yet, and a saved value of the wrong kind: on, as before.
  expect(validatedSettings({}).isEdgeTapMove).toBe(true);
  expect(validatedSettings({ isEdgeTapMove: "off" as unknown as boolean }).isEdgeTapMove).toBe(
    true,
  );
  expect(validatedSettings({ isEdgeTapMove: false }).isEdgeTapMove).toBe(false);
  expect(validatedSettings({ isEdgeTapMove: true }).isEdgeTapMove).toBe(true);
});
