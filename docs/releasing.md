# Alt-Xlsx の配布前チェック

## 対象を確定する

リポジトリのルートで `git status --short` と `git rev-parse HEAD` を実行し、ビルド対象の変更とコミットを記録します。テストに使うブックは合成データで作成します。

## Windows 版を作る

```powershell
cargo fmt --all -- --check
cargo test --workspace -j 4 --no-fail-fast
cargo clippy --workspace --all-targets -j 4 -- -D warnings
cargo build --locked --release -j 4 -p alt-xlsx -p alt-xlsx-cli
```

各コマンドの終了コードを確認し、失敗した場合は配布前に原因を修正します。標準のビルド先を使った場合、次の手順で実行ファイルを確認できます。

```powershell
.\target\release\alt-xlsx-cli.exe version
.\target\release\alt-xlsx-cli.exe eval '=SUM(1,2,3)'
Get-FileHash -Algorithm SHA256 -Path .\target\release\alt-xlsx.exe, .\target\release\alt-xlsx-cli.exe
```

## 配布するファイルを確認する

1. GUI 版で新規ブックを作成し、数値と数式を入力して保存します。再度開き、数式と表示値が維持されることを確認します。
2. CLI 版の上記の計算結果が 6 であることを確認します。
3. GUI と CLI の両方について、コピー先の SHA-256 とビルド元の値を照合します。ビルド対象のコミット、検証環境、結果を記録します。
4. LICENSE-MIT、LICENSE-APACHE、NOTICE、ATTRIBUTION.md と同梱素材に必要なライセンス文書を配布物に含めます。

このリポジトリでは [Release ジョブ](../.github/workflows/release.yml) が無効です。ブランチへの push だけでは署名済みインストーラーや公開リリースは生成されません。
