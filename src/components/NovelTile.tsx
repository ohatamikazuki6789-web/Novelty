import type { JSX } from "nsh";
import {
  badge,
  badgeDone,
  divider,
  episodeBand,
  Entry,
  type EntryChoice,
  EntryTitle,
  row,
  space,
  Txt,
  View,
  type Layout,
} from "novelty-ui";
import * as data from "../data";
import type { Novel } from "../data";
import { openWork, titleKey, type Place } from "../store";

/**
 * One work in a list: its title and who wrote it. What else there is to know of it is on its page.
 * Reads `props.novel` only inside JSX bindings so recycled cells follow their item.
 */
export function NovelTile(props: {
  novel: Novel;
  place: Place;
  /** False where the same work may stand in another list of the page: a name is there once. */
  named?: boolean;
  /** In place of the writer; nothing when it is empty. */
  about?: string;
  /** What is to be known of it at a glance. */
  note?: string;
  /** Unread badge text, outlined in accent blue. */
  unread?: string;
  /** Read to the latest episode. */
  done?: boolean;
  /** "連載中 296話 ・ 6日前 更新" under the writer. */
  meta?: string;
  /** Search/ranking card: story excerpt, points, genre, serial, updated, tags. */
  rich?: boolean;
  /** Opens the work's page when unset. */
  onPress?: () => void;
  menu?: readonly EntryChoice[];
  children?: JSX.Element;
}) {
  const title = () => props.novel.title ?? "タイトルなし";
  const about = () => props.about ?? props.novel.writer ?? "";
  const name = () => (props.named === false ? undefined : titleKey(props.novel, props.place));
  return (
    <View>
      <Entry
        title={title()}
        label={[title(), about(), props.note].filter((part) => part).join("。")}
        note={props.note}
        menu={props.menu}
        onPress={() => (props.onPress ?? (() => openWork(props.novel, props.place)))()}
      >
        <View testID={name()} sharedBounds={name()}>
          <EntryTitle lines={3}>{title()}</EntryTitle>
        </View>
        <If when={about() !== ""}>
          <Txt kind="small" tone="muted" lines={1}>
            {about()}
          </Txt>
        </If>
        <If when={props.meta !== undefined && props.meta !== ""}>
          <View style={{ ...row, gap: space.sm } satisfies Layout}>
            <If when={props.unread !== undefined}>
              <View style={badge()}>
                <Txt kind="small" tone="accent" strong>
                  {props.unread ?? ""}
                </Txt>
              </View>
            </If>
            <If when={props.done === true}>
              <View style={badge()}>
                <Txt kind="small" tone="muted" strong>
                  最新話まで読破済み
                </Txt>
              </View>
            </If>
            <Txt kind="small" tone="muted" lines={1}>
              {props.meta ?? ""}
            </Txt>
          </View>
        </If>
        <If when={props.rich === true}>
          <If when={(props.novel.story ?? "") !== ""}>
            <Txt kind="small" tone="muted" lines={3}>
              {props.novel.story ?? ""}
            </Txt>
          </If>
          <View style={[episodeBand(), { paddingLeft: space.md, paddingRight: space.md }]}>
            <Txt kind="small" tone="accent" strong lines={1}>
              {[data.metaText(props.novel), data.genreName(props.novel.source, props.novel.genreId)]
                .filter((part) => part && part !== "不明")
                .join("　")}
            </Txt>
            <Txt kind="small" tone="muted" lines={1}>
              {[
                data.serialLabel(props.novel),
                data.charsLabel(props.novel),
                data.updatedLabel(props.novel),
              ]
                .filter((part) => part)
                .join(" ・ ")}
            </Txt>
            <If when={(props.novel.keyword ?? "") !== ""}>
              <Txt kind="small" tone="muted" lines={2}>
                {(props.novel.keyword ?? "")
                  .split(" ")
                  .filter((k) => k.length > 0)
                  .join(" / ")}
              </Txt>
            </If>
          </View>
        </If>
        {props.children}
      </Entry>
      <View style={divider()} />
    </View>
  );
}
