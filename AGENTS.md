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
Codex を使う場合も人間が作業する場合も、以下を守ること。

### 作業開始前
1. この AGENTS.md を読む。
2. `git pull` で最新の状態を取得し、未コミットの変更がないか確認する。
3. GitHub の Issues / Pull Requests を見て、相手の作業状況と重複しないか確認する。

### ブランチとマージ
4. 作業ごとに専用ブランチを作る：`feature/<内容>` / `fix/<内容>` / `docs/<内容>`。
5. **`main` へ直接 push しない**。変更は必ず Pull Request 経由で統合する。
6. マージ前に CI（テスト＋ビルド）が通ることを確認する。
7. 強制 push（`--force`）は原則禁止。相手の変更を勝手に上書き・削除しない。

### 本番環境の保護
8. `main` へのマージ＝本番への自動デプロイであることを常に意識する。
9. Supabase の本番データに影響する変更（SQL の本番適用、データ削除、認証設定の変更）は、実行前に必ず相手の確認を取る。
10. マイグレーションは `supabase/` フォルダに SQL ファイルとして追加し、レビューを通してから本番へ適用する。
11. パスワード・APIキー・Secrets をコミットしない。各自のアカウントで認証する。

### 記録
12. 作業内容と残課題は Pull Request の説明か Issues に残す。
13. 不明点は推測で進めず、相手に確認する。
