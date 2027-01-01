import type { JSX } from "nsh";
import {
  badge,
  badgeDone,
  Button,
  divider,
  IconButton,
  metaBox,
  Entry,
  type EntryChoice,
  EntryTitle,
  row,
  siteBar,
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
  /** Kakuyomu my-page row: site bar, one-line title, writer and meta, a read button. */
  compact?: boolean;
  /** Opens where the user stopped; the row itself opens the work's page. */
  onRead?: () => void;
  /** Choosing works: a check stands where the read button would. */
  selecting?: boolean;
  selected?: boolean;
  onToggle?: () => void;
  /** Opens the work's page when unset. */
  onPress?: () => void;
  menu?: readonly EntryChoice[];
  children?: JSX.Element;
}) {
  const title = () => props.novel.title ?? "タイトルなし";
  const about = () => props.about ?? props.novel.writer ?? "";
  const name = () => (props.named === false ? undefined : titleKey(props.novel, props.place));
  const head = () => (
    <View style={{ flex: 1, minWidth: 0, gap: space.xs } satisfies Layout}>
      <View testID={name()}>
        <EntryTitle lines={props.compact === true ? 1 : 3}>{title()}</EntryTitle>
      </View>
      <If when={about() !== ""}>
        <Txt kind="small" tone="muted" lines={1}>
          {about()}
        </Txt>
      </If>
      <If
        when={
          (props.meta !== undefined && props.meta !== "") ||
          props.unread !== undefined ||
          props.done === true
        }
      >
        <View style={{ ...row, gap: space.sm } satisfies Layout}>
          <If when={props.unread !== undefined}>
            <View style={badge()}>
              <Txt kind="small" tone="accent" strong>
                {props.unread ?? ""}
              </Txt>
            </View>
          </If>
          <If when={props.done === true}>
            <View style={badgeDone()}>
              <Txt kind="small" tone="onAccent" strong>
                最新話まで読破済み
              </Txt>
            </View>
          </If>
          <If when={props.meta !== undefined && props.meta !== ""}>
            <View style={{ flex: 1, minWidth: 0 } satisfies Layout}>
              <Txt kind="small" tone="muted" lines={1}>
                {props.meta ?? ""}
              </Txt>
            </View>
          </If>
        </View>
      </If>
    </View>
  );
  return (
    <View>
      <Entry
        title={title()}
        label={[title(), about(), props.meta, props.unread, props.note]
          .filter((part) => part)
          .join("。")}
        note={props.note}
        menu={props.menu}
        action={
          props.compact === true ? (
            <View>
              <If when={props.selecting === true}>
                <IconButton
                  icon="checkSquare"
                  label={props.selected === true ? "選択を外す" : "選択する"}
                  on={props.selected === true}
                  onPress={() => props.onToggle?.()}
                />
              </If>
              <If when={props.selecting !== true && props.onRead !== undefined}>
                <Button label="読む" variant="secondary" onPress={() => props.onRead?.()} />
              </If>
            </View>
          ) : undefined
        }
        onPress={() => (props.onPress ?? (() => openWork(props.novel, props.place)))()}
      >
        <If when={props.compact === true}>
          <View style={{ ...row, alignItems: "stretch", gap: space.md } satisfies Layout}>
            <View style={siteBar(props.novel.source)} />
            {head()}
          </View>
        </If>
        <If when={props.compact !== true}>{head()}</If>
        <If when={props.rich === true}>
          <If when={(props.novel.story ?? "") !== ""}>
            <Txt kind="small" tone="muted" lines={3}>
              {props.novel.story ?? ""}
            </Txt>
          </If>
          <View style={metaBox()}>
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
                {data.tagsOf(props.novel.keyword).join(" / ")}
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
