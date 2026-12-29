# Alt-Xlsx

Alt-Xlsx は、Windows で表計算ブックを作成・編集するアプリです。数式で集計し、条件に合う行を絞り込み、グラフや印刷用の表にまとめられます。画面を開かずにブックを調べたり CSV に変換したりするためのコマンドライン版もあります。

## 最初の表を作る

1. `alt-xlsx.exe` を起動し、［ファイル］→［新規］→［空白のブック］を選びます。家計簿や成績表のテンプレートから始めることもできます。
2. A1 から C1 に「単価」「数量」「合計」、A2 に `120`、B2 に `3` を入力します。
3. C2 に `=A2*B2` と入力して Enter を押すと、合計は 360 です。数量を 5 に変えると、自動計算では 600 になります。
4. 見出しを選び、［ホーム］で太字や背景色を設定します。フォント欄の右下にある矢印から、書体・スタイル・サイズをまとめて変更できます。
5. ［ファイル］→［名前を付けて保存］で `売上.xlsx` として保存します。

## データを整理する

- **絞り込み**　見出しを含む表を選び、［データ］でフィルターを有効にします。列のメニューで値を選ぶか、比較条件・上位10件・平均より上などを指定して適用します。
- **固定幅の分割**　［データ］の区切り位置で `2,4` と指定すると、`東京AB末` は「東京」「AB」「末」の3列に分かれます。右側の出力先に空きがあることを確認してください。
- **試算**　シナリオ マネージャーで変化させるセルを指定し、現在の値を読み込んでセルごとに別の値を入力します。条件ごとに名前を付けて保存し、切り替えて結果を比べます。

## ファイルの互換性

編集用の保存形式は `.xlsx` です。`.xls`、`.xlsb`、`.ods` は一部のデータを取り込めます。形式によっては数式が保存時の値になり、書式や図形が引き継がれません。既存のブックにスライサー、セル内の部分書式、複雑な図形などがある場合は別名で保存し、開き直して確認してください。

## コマンドラインで使う

PowerShell で実行ファイルとブックのあるフォルダーを開きます。

```powershell
.\alt-xlsx-cli.exe info 売上.xlsx
.\alt-xlsx-cli.exe cat 売上.xlsx --range A1:C2
.\alt-xlsx-cli.exe eval '=SUM(120,240)'
.\alt-xlsx-cli.exe convert 売上.xlsx 売上.csv
```

シートを指定した変換や自動処理の例は [CLI ガイド](docs/cli.md) にあります。

## Windows でソースからビルドする

Git、Rust 1.95 以降の MSVC ツールチェーン、Visual Studio Build Tools の「C++ によるデスクトップ開発」と Windows SDK を用意します。初回は依存パッケージを取得するためにネットワーク接続が必要です。

```powershell
git clone https://github.com/fukamin-lab/alt-xlsx.git
Set-Location alt-xlsx
cargo build --locked --release -j 4 -p alt-xlsx -p alt-xlsx-cli
.\target\release\alt-xlsx.exe
```

標準の出力先は `target\release` です。`CARGO_TARGET_DIR` を設定している場合は、その配下の `release` に GUI と CLI が生成されます。

## 開発と検証

```powershell
cargo fmt --all -- --check
cargo test --workspace -j 4 --no-fail-fast
cargo clippy --workspace --all-targets -j 4 -- -D warnings
```

[配布前の確認](docs/releasing.md) · [数式の入力](docs/formula-input.md) · [マクロ](docs/macros.md)

## ライセンス

Alt-Xlsx は [GridCraft](https://github.com/storytold/gridcraft) から派生したソフトウェアです。[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) を選択できます。著作権表示と第三者素材の条件は [NOTICE](NOTICE) と [ATTRIBUTION.md](ATTRIBUTION.md) に記載しています。
