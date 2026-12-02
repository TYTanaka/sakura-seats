# さくら席（sakura-seats）

劇団ツインリーブス公演向けの座席予約アプリ。React + TypeScript + Vite。
バックエンドは Supabase（認証・DB・RPC）。本番は Cloudflare Pages で配信する。

- 本番：https://sakura-seats.pages.dev/
- 予約は「ゾーン＋人数」で受け付け、座席は当日 QR チェックイン時に自動割当する。
- スタッフ画面は Google ログイン＋許可リストで保護する。

## コマンド

```bash
npm ci            # 依存関係のインストール
npm run dev       # 開発サーバー
npm run test      # テスト（vitest）
npm run build     # 本番ビルド（tsc + vite）
```

ビルドには環境変数 `VITE_SUPABASE_URL` / `VITE_SUPABASE_ANON_KEY` が必要
（GitHub リポジトリ Variables と同じ値。anon key は公開可能なキー）。

## デプロイ

- `main` へ push（マージ）すると Cloudflare Pages が自動デプロイする。
- デプロイ設定の詳細は `CLOUDFLARE.md` を参照。
- Pull Request には Cloudflare Pages のプレビューが付く。

## 共同開発ルール（2名体制）

このリポジトリは2名（TYTanaka / tksugi）で共同開発・共同管理する。
ルートには公開中の予約アプリがあり、`ticket-sell/` には Rust、Axum、PostgreSQL を使うチケット販売版がある。チケット販売版の起動と検証は [README.md](ticket-sell/README.md)、詳しい作業手順は [AGENTS.md](ticket-sell/AGENTS.md) を参照する。以下は開発者と AI エージェントの両方に適用する。

### 作業開始前

1. `git status --short --branch` で未コミットの変更を確認し、`git fetch origin` で最新の `origin/main` を取得する。
2. GitHub の Issue、PR、CI、Ruleset の確認・操作には `gh` を使う。未導入なら [公式手順](https://cli.github.com/) に沿って導入してから作業する。専用コマンドがなければ `gh api` を確認し、ブラウザは `gh api` を含め `gh` で実行できない操作に限り使う。ブランチ作成、コミット、fetch、push は `git` を使う。
3. 機能・デザインの修正前に、進行中の Issue と PR を確認する。変更箇所、依存関係、マージ順、受け入れ条件を Issue に記録してから着手する。依存関係のない誤字修正などは、PR に理由を書けば Issue を省略できる。

### ブランチとマージ

4. 最新の `origin/main` から短命の作業ブランチを切る。必ず `feat/`、`fix/`、`design/`、`docs/` などの接頭語を付ける。コミットメッセージと PR は原則日本語で書き、関連 Issue がある場合は個別コミットとスカッシュコミットの件名に `#123` の形式で番号を入れる。
5. **`main` の変更はすべて PR 経由でスカッシュマージする。** `main` への直接 push と force push、作業ブランチから `main` へのローカルマージ、`main` の削除、管理者を含めた保護のバイパスは禁止する。
6. 最新の `main` を取り込み、競合を解消する。最新差分の自己レビュー、レビュー会話の解決、必須チェック `test-and-build`、`ticket-sell-rust-test`、`ticket-sell-web-build` の成功を確認する。購入・座席・決済・認証・分配・入場・DB の変更は、該当するスモークテストも確認する。
7. 上記の条件を満たせば他者の承認を待たず、PR 作成者がマージできる。AI は依頼範囲で Issue・PR の作成や更新を行い、明示的に依頼された場合にマージする。データ削除、共有履歴の書き換え、保護を弱める設定変更などを行う前に、対象・影響・復旧方法を示して依頼者の確認を得る。

### 本番環境の保護

8. `main` へのマージ＝本番への自動デプロイであることを常に意識する。
9. Supabase の本番データに影響する変更（SQL の本番適用、データ削除、認証設定の変更）は、実行前に必ず相手の確認を取る。
10. マイグレーションは `supabase/` フォルダに SQL ファイルとして追加し、レビューを通してから本番へ適用する。
11. パスワード・APIキー・Secrets をコミットしない。各自のアカウントで認証する。
12. Cloudflare の操作には `cf` CLI を使う。プロジェクトに Wrangler 設定ファイルがある場合は Wrangler を使う。

### 記録

13. 作業内容、検証結果、残課題は Pull Request の説明か Issue に残す。
14. 不明点は推測で進めず、相手に確認する。
