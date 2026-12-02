# チケット販売版の共同開発

## 取得と起動

1. Git、GitHub CLI、Docker Compose を用意します。`gh auth status` で認証を確認し、`gh repo clone tanaka-teams/sakura-seats` で取得します。
2. [README.md](README.md) に沿って、リポジトリのルートでデモ環境を起動します。Web を単独で検証する場合は Node.js 24 を使います。

## IssueからPRへ

[AGENTS.md](AGENTS.md) に沿って、着手前に Issue で変更範囲・依存関係を確認します。作業ブランチを `origin/main` から切り、テストと自己レビューを済ませて PR を提出します。最新の `main` への同期と必須 CI の成功を確認してから `gh pr merge --squash` で統合します。
