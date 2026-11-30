# さくら席の共同開発

GitHubの招待が届いたら、自分のアカウントで通知から承認します。CloudflareとSupabaseの権限が必要な作業は、それぞれの招待を自分のアカウントで承認します。パスワード・APIトークンは各自で管理し、二段階認証を設定してください。

## 取得と起動

1. Git、Node.js 22、npmを用意します。GitHubでさくら席を開き、`Code` に表示される最新のクローンURLを `git clone` に渡します。
2. リポジトリ直下で `npm ci`、`npm run dev` を実行し、表示されたローカルURLを開きます。環境変数なしのローカルモードから始めます。
3. API連携を試す場合は、分離済みのテスト用Supabaseの `VITE_SUPABASE_URL` と `VITE_SUPABASE_ANON_KEY` を `.env.local` に設定します。試験データだけを作り、サービスロールキーはフロントエンドに設定しません。
4. `npm run test` で既存テスト、`npm run build` で型とビルドを確認します。`npm run preview` はローカルのビルド成果物を表示します。

## IssueからPRへ

`AGENTS.md` を読み、GitHub Issueの担当と既存のPRを確認します。`git fetch origin` を実行し、`git switch -c feature/<issue番号>-<短い名前> origin/main` のように作業ブランチを作ります。テスト後に対象ファイルだけをコミットし、`git push -u origin HEAD` でPRを提出します。変更の目的、確認方法、残課題をPRへ書き、もう一人が確認してからマージします。

## デプロイ・DB・復旧

- 本番はCloudflare Pagesです。`CLOUDFLARE.md`、ダッシュボードのGit接続、Production branch、直近のデプロイを照合します。GitHub Pagesは移転案内の構成なので、手動ワークフローの実行前に公開先を確認します。
- PagesのPreviewでは分離したテスト用Supabaseを指定するか、連携用変数を省きます。接続先を確認できるまで、共有プレビューで予約・スタッフ操作を試しません。
- SupabaseのSQL変更は `supabase/` に記録し、過去の適用状態を確認します。分離した環境でRLS、API、予約権限をテストし、本番適用はバックアップ取得と双方の確認後に行います。履歴SQLの一括再実行は避けます。
- デプロイ失敗時はCloudflare PagesのデプロイログとGitHubのPRチェックを確認します。API側のエラーはSupabaseのログで確認します。デプロイを戻す場合は直前の正常なデプロイを選び、DB変更の有無を別途確認します。
