import {
  flex1,
  IconButton,
  Inset,
  readerAccentColor,
  readerDivider,
  row,
  Scroll,
  space,
  Txt,
  View,
} from "novelty-ui";

/** One row of the contents: its height, and where the list starts for an episode. */
export const TOC_ROW = space.xl * 2 + space.sm;

type InkTone = "readerInk" | "readerPaperInk" | "default";
type MutedTone = "readerMuted" | "readerPaperMuted" | "muted";
type AccentTone = "readerAccent" | "readerPaperAccent" | "accent";

/** The contents over the reader: the work at the top, its episodes below. */
export function ReaderToc(props: {
  top: number;
  /** The reader's paper: its background name, color, and the tones written on it. */
  paper: string;
  bg: string;
  inkTone: InkTone;
  mutedTone: MutedTone;
  accentTone: AccentTone;
  workTitle: string;
  writer: string;
  meta: string;
  episodes: { index: number }[];
  episode: number;
  titleOf: (index: number) => string;
  onClose: () => void;
  onDetail: () => void;
  onSelect: (index: number) => void;
}) {
  const tone = (index: number): AccentTone | MutedTone | InkTone => {
    if (index === props.episode) return props.accentTone;
    return index < props.episode ? props.mutedTone : props.inkTone;
  };
  return (
    <View
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        backgroundColor: props.bg,
      }}
    >
      <View style={{ paddingTop: props.top }}>
        <Inset>
          <View style={{ ...row, gap: space.md }}>
            <IconButton
              icon="arrowLeft"
              label="戻る"
              tone={props.inkTone}
              onPress={props.onClose}
            />
            <Txt kind="title" tone={props.inkTone}>
              目次
            </Txt>
          </View>
        </Inset>
        <View style={readerDivider(props.paper)} />
        <Inset>
          <View
            accessibilityLabel="作品の詳細"
            style={{ ...row, justifyContent: "space-between" }}
            onPress={props.onDetail}
          >
            <View style={flex1}>
              <Txt kind="title" tone={props.inkTone} lines={2}>
                {props.workTitle}
              </Txt>
              <Txt tone={props.mutedTone}>{props.writer}</Txt>
              <Txt kind="small" tone={props.mutedTone}>
                {props.meta}
              </Txt>
            </View>
            <IconButton
              icon="caretRight"
              label="作品の詳細"
              tone={props.inkTone}
              onPress={props.onDetail}
            />
          </View>
        </Inset>
        <View style={readerDivider(props.paper)} />
      </View>
      <Scroll style={flex1} contentOffset={{ y: Math.max(0, (props.episode - 2) * TOC_ROW) }}>
        <Each of={props.episodes} key={(e) => e.index}>
          {(e) => (
            <View
              accessibilityLabel={props.titleOf(e().index)}
              style={{
                ...row,
                gap: space.md,
                height: TOC_ROW,
                paddingLeft: space.lg,
                paddingRight: space.lg,
              }}
              onPress={() => props.onSelect(e().index)}
            >
              <View
                style={{
                  width: space.sm,
                  height: space.sm,
                  borderRadius: space.xs,
                  backgroundColor:
                    e().index === props.episode ? readerAccentColor(props.paper) : "transparent",
                }}
              />
              <Txt tone={tone(e().index)} strong={e().index >= props.episode} lines={1}>
                {props.titleOf(e().index)}
              </Txt>
            </View>
          )}
        </Each>
      </Scroll>
    </View>
  );
}
