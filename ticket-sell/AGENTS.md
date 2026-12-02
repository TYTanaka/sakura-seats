# チケット販売プロジェクトの共同開発ルール

この文書は、`ticket-sell/` を編集する開発者と AI エージェントに適用する。リポジトリ全体のルールは [ルートの AGENTS.md](../AGENTS.md) に従う。作業を始める前に第1〜4節を読み、マージ、GitHub 設定、テストの手順は該当する節を参照する。アプリの起動方法と構成は [README.md](README.md) に従う。

## 1. 依存関係を整理した Issue を作ってから着手する

機能・デザインの変更や不具合修正は、実装前に GitHub Issue を作成する。すでに同じ目的の Issue があれば、必要な情報を追記して使う。着手前に既存の Issue、進行中の PR、変更対象のファイルを調べ、次を Issue に記録する。

```markdown
## 目的と変更範囲

どの画面・機能を、なぜ変更するか。

## 依存関係とマージ順

- 先に取り込む Issue / PR と、その理由
- 同時進行の作業と重なるファイル・API・DB マイグレーションなど
- 後続の作業とマージ順。該当する依存がなければ「なし」と記載

## 受け入れ条件と検証

- 変更後に成立すべき挙動と、確認するテストケース
```

同じ箇所を複数人が変更する場合は、担当範囲とマージ順を関係者とそろえる。先行 PR の変更を前提にする作業は、その PR を `main` に取り込んでから着手する。途中で依存が見つかった場合は Issue と PR を更新し、先行 PR の統合前に後続 PR をマージしない。

依存関係がなく、挙動やデザインに影響しない誤字・リンク切れの修正や整形に限り、Issue を省略できる。省略理由は PR 本文に書く。小さな変更でも、購入者やスタッフの操作・表示仕様が変わる場合は Issue を作る。

## 2. 最新の `main` から短命ブランチを切る

1つの目的につき1本の作業ブランチと PR を使う。長期の開発用ブランチは設けない。作業前に `git status --short --branch` で現在のブランチと未コミットの差分を確認する。別の作業が残っていれば、その変更を保ったまま別の作業ツリーを使うなどして、差分を混ぜずに進める。

作業ブランチ名の先頭には必ず `<種別>/` を付ける。接頭語に続けて、作業内容が分かる英小文字とハイフンの名前を付ける。Issue 番号を含める場合は `fix/123-payment-retry` のように接頭語の直後に置く。

| 接頭語 | 用途 | 例 |
| --- | --- | --- |
| `feat/` | 機能追加・仕様変更 | `feat/124-ticket-history` |
| `fix/` | 不具合修正・緊急修正 | `fix/123-payment-retry` |
| `design/` | 画面の見た目や操作性の改善 | `design/125-mobile-seat-map` |
| `refactor/` | 挙動を維持した内部整理 | `refactor/126-seat-allocation` |
| `test/` | テストのみの変更 | `test/127-check-in` |
| `docs/` | 文書のみの変更 | `docs/correct-readme-link` |
| `ci/` | CI 設定の変更 | `ci/128-pr-checks` |
| `chore/` | 依存更新などの保守作業 | `chore/129-update-dependencies` |
| `revert/` | 取り込み済みの変更の取り消し | `revert/130-seat-map` |

```powershell
git status --short --branch
git fetch origin
git switch -c fix/123-payment-retry origin/main
```

作業中も `git fetch origin` で `origin/main` の更新を確認する。共有ブランチに最新の `main` を取り込むときは、作業ブランチ上で `git merge -m 'chore: 最新の main を取り込む (#123)' origin/main` を使う。`#123` は該当する Issue 番号に置き換える。競合が起きたら両方の変更の目的と受け入れ条件を確認し、残す挙動が判断できなければ関係者と合意してから解消する。解消後は差分を見直し、影響するテストをやり直す。共有ブランチの履歴は書き換えない。

## 3. コミットと PR は原則日本語で書く

コミットの件名、Issue と PR のタイトル・本文、レビューでのやり取りは原則日本語で書く。識別子、コマンド、エラー文は元の表記を使う。

Issue がある変更では、**すべての作業コミットと `main` に入るスカッシュコミットの件名に `#Issue番号` を入れる**。作業ブランチに `main` を取り込んでマージコミットができる場合も、件名を設定する。Issue を省略した微細な変更だけは番号を省略する。

```text
fix: 決済を再試行したときに既存の注文を返す (#123)
chore: 最新の main を作業ブランチに取り込む (#123)
docs: README のリンク切れを修正
```

PR は `main` を対象にする。作業中の共有には Draft PR を使い、自己レビューと必要なローカル検証が済んだらレビュー可能な状態にする。Issue の受け入れ条件をすべて満たす PR では本文に `Closes #123` を使い、一部を対応する PR では `Refs #123` などで参照する。

```markdown
## 目的と変更内容

関連 Issue と、この PR で変わる挙動。Issue を省略した場合は理由。

## 依存関係

先行 PR、マージ順、競合の解消内容。該当しなければ「なし」。

## 検証結果

実行したコマンド、確認したケース、結果。未実施や未確認があれば理由。
画面変更の場合は、PC・スマホで確認した画面と必要に応じたスクリーンショット。
```

## 4. AI の GitHub 操作は依頼の範囲で行う

### GitHub の操作は `gh` コマンドで行う

- Issue・PR・CI・Ruleset の確認や変更には `gh` を使う。専用のサブコマンドがない場合は `gh api` で操作できるか確認する。コミットやブランチの作成、`fetch`、`push` などの Git 操作には `git` を使う。
- 作業前に `gh --version` で利用できることを確認する。見つからない場合は、公式手順で導入し、`gh --version` が通ってから作業を始める。GitHub を操作する前に `gh auth status` で認証状態も確認する。[GitHub CLI の導入手順](https://cli.github.com/)
- ブラウザでの GitHub 操作は、`gh api` を含め `gh` で実行できない操作に限る。`gh` の未導入、認証エラー、権限不足の場合は原因を解消してから作業する。

### 操作対象と変更の影響を確認する

- 操作前に対象リポジトリ、Issue・PR 番号、ローカルとリモートのブランチ、PR のベースを確認する。ソースのみでリモートが特定できない場合は、推測したリポジトリに操作しない。
- AI は依頼範囲で調査、編集、検証、コミット、作業ブランチへの push、Issue・PR の作成・更新を進められる。コメントの投稿やレビュー依頼は、依頼に含まれる場合に実行する。マージは依頼に明示されている場合に限り、第5節の条件を確認して行う。
- データを削除・上書きするマイグレーション、共有環境のデータ削除、履歴を失う Git 操作、保護を弱める設定変更などは、破壊的な操作として扱う。実行前に対象、変更内容、影響、復旧方法を依頼者に示し、本人の確認を得る。`main` の保護に反する操作は第6節に従う。
- Issue、PR、ログ、スクリーンショットには、シークレット、実際の購入者情報、確認コード、利用できるチケット URL や QR を載せない。検証にはダミーデータを使う。
- Cloudflare を操作する場合は `cf` CLI を使う。プロジェクトに `wrangler.toml`、`wrangler.json`、`wrangler.jsonc` のいずれかがある場合は Wrangler を使う。

### GitHub CLI で Issue と PR を扱う

以下の `123` は Issue 番号、`456` は PR 番号の例。`gh` コマンドは対象リポジトリのチェックアウトで実行する。別の場所から操作する場合は確認済みの `--repo OWNER/REPO` を指定する。まず対象を調べ、既存の Issue や PR があれば再利用する。

```powershell
gh repo view --json nameWithOwner,defaultBranchRef
gh issue list --search '決済 再試行'
gh issue view 123
gh pr view 456 --json state,isDraft,baseRefName,headRefOid,mergeable,mergeStateStatus,url
gh pr diff 456
gh pr checks 456 --required --watch
```

新規作成時は第1・3節に沿った本文を用意する。例では UTF-8 の `issue-body.md` と `pr-body.md` に本文を書き、作業ブランチと依頼範囲を確認してから必要な操作を実行する。本文用の一時ファイルはコミット対象から外す。

```powershell
gh issue create --title '決済の再試行で同じ注文を返す' --body-file issue-body.md
git push -u origin fix/123-payment-retry
gh pr create --base main --head fix/123-payment-retry --draft --title '決済の再試行を修正する' --body-file pr-body.md
gh pr ready 456
```

## 5. 最新の差分と CI を確認してスカッシュマージする

**他者からの承認は必須としない。** PR 作成者は、以下の条件をすべて満たせば自分の PR をマージできる。

1. PR が開いていて Draft が解除され、ベースが `main` である。Issue の受け入れ条件を満たし、先行 PR は統合済みである。
2. 最新の `main` を作業ブランチに取り込み、競合のない状態で push している。`main` がさらに更新された場合は、取り込みと検証をやり直す。
3. 最新コミットの PR 差分を自己レビューしている。Issue に関係する変更に絞られているか、既存の購入・スタッフ導線、データ、認証境界に意図しない影響がないかを確認する。`git diff --check origin/main...HEAD` で空白エラーや競合マーカーも確認する。
4. レビュー指摘があれば対応や判断をコメントに残し、会話を解決している。挙動に関する判断が分かれた場合は関係者と確認する。GitHub 上でマージを妨げる `Request changes` が出ている場合は、指摘を解消してレビューした人に再確認を依頼する。
5. 最新コミットの必須 CI がすべて成功し、第7節で該当する追加検証も済んでいる。必須 CI の未設定、未実行、スキップ、失敗、結果未確認はマージを止める理由として扱う。

`gh pr merge --squash` で統合する。スカッシュコミットの件名は第3節に従い、直前に確認した PR の `headRefOid` を `--match-head-commit` に指定する。確認後に PR のコミットが変わっていた場合は、最新の差分と検証結果を確かめ直す。[GitHub CLI のマージコマンド](https://cli.github.com/manual/gh_pr_merge)

```powershell
# <確認済みSHA> は直前にレビューした headRefOid に置き換える。
gh pr merge 456 --squash --match-head-commit '<確認済みSHA>' --subject 'fix: 決済の再試行を修正 (#123)'
```

統合後は `gh pr view` でマージ済みであることを確認し、PR URL と検証結果を共有する。同じ作業ブランチは次の PR に使い回さない。障害時も `fix/` または `revert/` ブランチと PR を使い、同じ条件でマージする。

## 6. GitHub Ruleset で `main` を保護する

`main` への直接 push と force push、`main` の削除は禁止する。作業ブランチをローカルで `main` にマージすることも禁止する。管理者、チーム、GitHub App を含め、バイパスは認めない。`gh pr merge --admin` による迂回や、個別の PR を通すための Ruleset の一時解除も禁止する。

下表は管理者が設定・照合する項目。必須チェック名には、対象リポジトリで実際に成功した CI のチェック名を使う。[Ruleset の設定手順](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/creating-rulesets-for-a-repository) · [利用できるルール](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)

| GitHub の設定 | 設定値 |
| --- | --- |
| Branch ruleset の対象と状態 | `refs/heads/main`、`Active` |
| Bypass list | 空欄 |
| Require a pull request before merging | 有効 |
| Required approvals | `0`。Code Owner 承認、最新 push の承認、チーム別の承認要件は無効 |
| Require conversation resolution before merging | 有効 |
| Require status checks to pass before merging | 有効。既存予約アプリの `test-and-build`、販売版の `ticket-sell-rust-test` と `ticket-sell-web-build` を登録 |
| Require branches to be up to date before merging | 有効 |
| Block force pushes / Restrict deletions | 有効 |
| Restrict updates | 無効。空のバイパス一覧と併用すると通常の PR マージも妨げるため |
| 許可するマージ方式 | `Squash` のみ。リポジトリのマージ方式の設定も合わせる |

導入時は先に PR 上で CI チェックを実行し、成功したチェック名を登録する。必須チェックが全 PR で実際に走ることを確認する。`main` に重ねて適用される組織 Ruleset や従来のブランチ保護も照合し、承認数などが合意と食い違う場合は管理者に知らせる。`gh pr checks` と `gh pr view` で、チェック待ち・失敗・ベースが古い状態がマージを止めることも確認する。

Ruleset の確認・設定には `gh api` を使う。`main` に適用されるルールは、確認済みの `OWNER/REPO` を指定して `gh api --paginate 'repos/OWNER/REPO/rules/branches/main'` で確認する。バイパス一覧は、Ruleset への書き込み権限がある管理者が詳細を取得し、`bypass_actors` が空の配列であることを確認する。権限がない場合、この項目はレスポンスから省略される。[ブランチに適用されるルールの取得](https://docs.github.com/en/rest/repos/rules#get-rules-for-a-branch) · [Ruleset の詳細取得](https://docs.github.com/en/rest/repos/rules#get-a-repository-ruleset)

## 7. 共通チェックに変更箇所のテストを加える

すべての PR で Rust テストと Web の型チェック・ビルドを通す。購入、座席在庫、決済、認証、座席公開、分配、入場、DB に関わる変更では、隔離したデモ環境で `tests/smoke.py` も実行する。画面変更は PC とスマホで対象の操作を通し、見た目に加えて入力、エラー表示、操作の継続や復帰を確認する。

不具合修正では原則として回帰テストを追加する。可能なら修正前の不具合を検知し、修正後に通ることを確認する。機能変更では、影響する範囲の正常系、異常系、境界値を選ぶ。在庫や決済など同時更新があり得る処理では、同時実行と再試行も検証する。

### 共通チェックの実行コマンド

リポジトリ直下の `ticket-sell/` で実行する。Docker の `test` ステージは Rust 1.93 で `cargo test --release --locked` を実行する。Web は Node.js 24 を使い、`npm ci` でロックファイルどおりに依存を入れる。

```powershell
docker build --target test .
npm ci --prefix web
npm run build --prefix web
```

### API スモークテストは空のデモ DB で実行する

テストは販売状態、座席在庫、注文、入場記録を変更する。実行ごとに新しい Compose プロジェクト名と空きポートを使い、`/health` の応答を確認してからテストを開始する。下の `18080` は空きポートに置き換えられる。再試行時も新しいプロジェクト名を使う。

```powershell
$qaProject = 'beanstalk-qa-' + ([guid]::NewGuid().ToString('N').Substring(0, 8))
$previousTicketsPort = $env:TICKETS_PORT
$env:TICKETS_PORT = '18080'
$qaUrl = "http://localhost:$env:TICKETS_PORT"

try {
    docker compose -p $qaProject up --build -d
    if ($LASTEXITCODE -ne 0) { throw '検証環境を起動できませんでした' }

    curl.exe --fail --silent --show-error --max-time 3 --retry 30 --retry-all-errors --retry-delay 2 "$qaUrl/health"
    if ($LASTEXITCODE -ne 0) { throw '検証環境のヘルスチェックに失敗しました' }

    python tests/smoke.py $qaUrl
    if ($LASTEXITCODE -ne 0) { throw 'API スモークテストに失敗しました' }
} finally {
    docker compose -p $qaProject down
    $env:TICKETS_PORT = $previousTicketsPort
}
```

`down` の後も DB ボリュームは残る。検証用ボリュームを削除する場合は対象がその実行で作成したものか確認し、第4節の破壊的操作の手順に従う。

### 変更に応じて選ぶテストケース

| 対象 | 確認するケースと期待結果 |
| --- | --- |
| 連席・在庫 | 最後の連席を2件で取り合うと、1件だけ確保でき、もう1件は `409` になる。通路や欠番をまたぐ席は連席に含めない。同じ確保リクエストを再送すると既存の確保結果が返る。 |
| 決済・注文 | 同じ座席確保に対する決済を同時に再試行しても、同じ注文を返す。連絡先未登録の決済は拒否する。同じメールでも別の座席確保から購入した注文は履歴に別々に載る。 |
| 購入者認証 | 未認証では座席確保や注文履歴にアクセスできない。確認コードの誤入力、再発行前のコード、使用済みコード、別セッションでの入力は拒否する。他の購入者の仮確保や履歴は利用できない。 |
| 販売・座席公開 | 公開前の注文に座席は公開されない。古い割り当て案の承認は `409` になる。承認後は連席や車椅子席の割り当て、座席通知と QR 付き PDF を確認する。 |
| 分配・席の変更 | 分配の再試行は同じ結果を返し、元の QR URL は無効になる。購入者の同意がない席変更は拒否され、同意後は分配済みチケットにも変更が反映される。 |
| 入場受付 | 同じチケットを同時に2回読み取ると、初回のみ入場として記録され、2回目は入場済みになる。席変更前に発行した PDF でも受付時の表示は変更後の席になる。 |
| DB マイグレーション | 新規 DB と既存データ入りの検証用 DB で、アプリが起動し、購入・座席割り当て・入場の既存記録を引き継げる。該当する場合は制約とデータの復旧方法も確認する。 |
| スタッフ認証・画面 | Access 設定を変えた場合は、許可したスタッフの操作と未認証での拒否を検証する。画面変更は PC とスマホで対象導線を操作し、座席選択、入力中のエラー、戻る操作など変更に関係する箇所を確かめる。 |

既存の連席テストは [`src/domain.rs`](src/domain.rs)、購入から入場までの API 検証は [`tests/smoke.py`](tests/smoke.py) を参照する。既存テストで検証していないマイグレーションや Access の動作、画面操作は個別に確認し、PR に結果を残す。

## 困ったときの確認先

仕様や依存関係は該当 Issue、差分と検証結果は該当 PR で関係者に確認する。権限や Ruleset、必須チェックの設定に関する疑問はリポジトリ管理者に確認する。

| 用語 | このリポジトリでの意味 |
| --- | --- |
| Issue / PR | 作業の目的と依存関係を記録するチケット / 変更をレビューして取り込むための Pull Request |
| Ruleset | PR 経由の変更や必須 CI など、GitHub がブランチに適用するルール |
| スカッシュマージ | PR 内の作業コミットを1件にまとめて `main` に取り込む方式 |
