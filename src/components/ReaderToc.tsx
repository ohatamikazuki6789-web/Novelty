import {
  ACCENT,
  divider,
  flex1,
  IconButton,
  Inset,
  row,
  screen,
  Scroll,
  space,
  Txt,
  View,
} from "novelty-ui";

/** One row of the contents: its height, and where the list starts for an episode. */
export const TOC_ROW = space.xl * 2 + space.sm;

/** The contents over the reader: the work at the top, its episodes below. */
export function ReaderToc(props: {
  top: number;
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
  const tone = (index: number): "accent" | "muted" | "default" => {
    if (index === props.episode) return "accent";
    return index < props.episode ? "muted" : "default";
  };
  return (
    <View style={[screen(), { position: "absolute", top: 0, left: 0, right: 0, bottom: 0 }]}>
      <View style={{ paddingTop: props.top }}>
        <Inset>
          <View style={{ ...row, gap: space.md }}>
            <IconButton icon="arrowLeft" label="戻る" onPress={props.onClose} />
            <Txt kind="title">目次</Txt>
          </View>
        </Inset>
        <View style={divider()} />
        <Inset>
          <View
            accessibilityLabel="作品の詳細"
            style={{ ...row, justifyContent: "space-between" }}
            onPress={props.onDetail}
          >
            <View style={flex1}>
              <Txt kind="title" lines={2}>
                {props.workTitle}
              </Txt>
              <Txt tone="muted">{props.writer}</Txt>
              <Txt kind="small" tone="muted">
                {props.meta}
              </Txt>
            </View>
            <IconButton icon="caretRight" label="作品の詳細" onPress={props.onDetail} />
          </View>
        </Inset>
        <View style={divider()} />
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
                  backgroundColor: e().index === props.episode ? ACCENT() : "transparent",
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
