import { ListGroup, PageScroll, RadioRows, SliderRow, SwitchRow } from "novelty-ui";
import * as data from "../data";
import { AppPage } from "../components/AppPage";
import { commitSettings, previewSetting, settings, updateSetting } from "../store";

export function ReaderSettingsPage() {
  const s = () => settings();
  const minLineHeight = () =>
    s().isRubyEnabled ? data.MIN_LINE_HEIGHT_WITH_RUBY : data.MIN_LINE_HEIGHT_WITHOUT_RUBY;

  return (
    <AppPage title="本文の表示">
      <PageScroll above="edge">
        <ListGroup title="文字と行間">
          <SliderRow
            label="文字サイズ"
            value={s().fontSize}
            min={10}
            max={30}
            step={0.5}
            digits={1}
            onChange={({ value }) => previewSetting("fontSize", value)}
            onChangeEnd={() => {
              void commitSettings();
            }}
          />
          <SliderRow
            label="行間"
            value={s().lineHeight}
            min={minLineHeight()}
            max={3}
            step={0.1}
            digits={1}
            onChange={({ value }) => previewSetting("lineHeight", value)}
            onChangeEnd={() => {
              void commitSettings();
            }}
          />
        </ListGroup>
        <ListGroup title="フォント">
          <RadioRows
            label="フォント"
            options={[
              { value: "mincho", title: "あ　明朝" },
              { value: "gothic", title: "あ　ゴシック体" },
            ]}
            value={s().readerFont}
            onChange={({ value }) => {
              void updateSetting("readerFont", value);
            }}
          />
        </ListGroup>
        <ListGroup title="文字の太さ">
          <RadioRows
            label="文字の太さ"
            options={[
              { value: "standard", title: "標準" },
              { value: "bold", title: "太め" },
              { value: "bolder", title: "もっと太い" },
            ]}
            value={s().readerWeight}
            onChange={({ value }) => {
              void updateSetting("readerWeight", value);
            }}
          />
        </ListGroup>
        <ListGroup title="背景色">
          <RadioRows
            label="背景色"
            options={[
              { value: "system", title: "テーマに合わせる" },
              { value: "white", title: "白" },
              { value: "black", title: "黒" },
              { value: "kinari", title: "生成り" },
            ]}
            value={s().readerBackground}
            onChange={({ value }) => {
              void updateSetting("readerBackground", value);
            }}
          />
        </ListGroup>
        <ListGroup title="レイアウト">
          <SwitchRow
            title="スクロールで次の話へ"
            subtitle="横書きで下にスクロールして読み進めます。話の終わりで止まり、強く引っ張ると次の話へ進みます。縦書きとは同時に使えません"
            checked={s().isContinuousScroll}
            onChange={({ checked }) => {
              void updateSetting("isContinuousScroll", checked);
            }}
          />
          <SwitchRow
            title="縦書き"
            subtitle="スクロールで次の話へとは同時に使えません"
            checked={s().isVertical}
            onChange={({ checked }) => {
              void updateSetting("isVertical", checked);
            }}
          />
          {s().isVertical ? (
            <SwitchRow
              title="ページ送り"
              subtitle="オフにすると横スクロールになります"
              checked={s().isPageFlip}
              onChange={({ checked }) => {
                void updateSetting("isPageFlip", checked);
              }}
            />
          ) : null}
          <SwitchRow
            title="左右端タップで話移動"
            subtitle="画面の左端をタップすると前の話、右端をタップすると次の話へ進みます。縦書きのページ送りではページがめくれます。真ん中のタップで操作バーを出すのはどちらでもできます"
            checked={s().isEdgeTapMove}
            onChange={({ checked }) => {
              void updateSetting("isEdgeTapMove", checked);
            }}
          />
          <SwitchRow
            title="ルビを表示"
            subtitle="オフにすると行間をさらに狭くできます"
            checked={s().isRubyEnabled}
            onChange={({ checked }) => {
              void updateSetting("isRubyEnabled", checked);
            }}
          />
        </ListGroup>
      </PageScroll>
    </AppPage>
  );
}

export function AppearanceSettingsPage() {
  const modes = [
    {
      value: "system",
      title: "端末の設定に合わせる",
      description: "端末がダークモードのときは自動で暗くなります",
    },
    { value: "light", title: "ライト", description: "明るい背景に暗い文字" },
    { value: "dark", title: "ダーク", description: "暗い背景に明るい文字" },
  ] as const;
  return (
    <AppPage title="外観">
      <PageScroll above="edge">
        <ListGroup title="テーマ">
          <RadioRows
            label="テーマ"
            options={modes}
            value={settings().themeMode}
            onChange={({ value }) => {
              void updateSetting("themeMode", value);
            }}
          />
        </ListGroup>
      </PageScroll>
    </AppPage>
  );
}
