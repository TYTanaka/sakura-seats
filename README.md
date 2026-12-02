# ジャックと豆の木！？ チケット販売

Rust、Axum、PostgreSQLで実装したシングル公演用のチケット販売サイトです。購入画面はTypeScriptとReactで実装し、Viteのビルド結果をAxumが配信します。Docker Composeの初期設定はローカルのテスト環境です。

## 起動

Docker DesktopまたはDocker EngineとComposeを起動し、リポジトリのルートで実行します。この手順で起動するのはデモ版です。

~~~sh
docker compose up --build -d
~~~

- 公演サイトは [localhost:8080](http://localhost:8080/)
- スタッフ画面は [localhost:8080/staff](http://localhost:8080/staff)
- 確認コード・購入完了通知・PDFは [スタッフ画面のテストメール](http://localhost:8080/staff#mail)

テストでは任意のメールアドレスで購入できます。確認コードはテストメールに届きます。購入後、スタッフ画面の「販売・座席公開」で「テスト販売を締め切る」「割り当てを確認」「割り当てを承認」の順に操作すると、座席とQR付きPDFを確認できます。

フロントエンドの型チェックとビルドを単独で実行する場合は、Node.js 24を用意し、リポジトリのルートで実行します。成果物は `web/dist` に出力されます。

~~~powershell
npm ci --prefix web
npm run build --prefix web
~~~

## バックエンドの層

| 層 | ファイル | 担当 |
|---|---|---|
| HTTP | `src/presentation.rs` | ルート、入力の取り出し、認証境界、レスポンス |
| ユースケース | `src/application/` | 購入、本人確認、購入履歴、分配、座席公開、受付 |
| ドメイン | `src/domain.rs` | 券種、料金、座席の連続性、グループの割り当て |
| インフラ | `src/infrastructure/` | PostgreSQL、Cloudflare Accessの署名検証、確認コード、QR・PDF |

PostgreSQLの公演設定行をロックし、座席在庫と注文の更新を直列化します。各注文に対し決済1件、各座席に対し有効な割り当て1件を制約で保証します。入場受付は最初の1回だけ記録します。連席の探索は通路と座席番号の欠番で区切った列を使います。公式座席図に基づく固定席451席から見切れ席24席を除き、車椅子席を別枠で2枠追加しています。介護者席は同じDゾーンの10列5番と11列5番を専用席に対応させています。

## 検証

通常のローカルデータと分けるため、新規のComposeプロジェクトと空きポートで実行します。Dockerイメージの初回ビルドには時間がかかります。

~~~powershell
docker build --target test .
$env:TICKETS_PORT = '18080'
docker compose -p beanstalk-qa up --build -d
python tests/smoke.py http://127.0.0.1:18080
docker compose -p beanstalk-qa down
~~~

スモークテストは、同じ最後の連席を取り合う購入、決済の再試行、同一メールの複数購入、座席公開、QR付きPDF、分配、座席変更、入場処理の重複を検証します。新たにテストする場合は、未使用のComposeプロジェクト名に変えてください。

## 本番連携

販売版の実行には、Axum コンテナを常時稼働させる環境と PostgreSQL が必要です。旧予約サイトの Cloudflare Pages 向けビルドと Supabase のデータは引き継ぎません。GitHub Actions はテストとビルドを行います。

この版はテスト決済とアプリ内のテストメールで動きます。本番では決済業者とメール配信サービスの実装が必要です。カード決済の期限・結果通知・冪等キーの仕様は業者選定後に接続します。

スタッフ認証用に `APP_MODE=access`、`ACCESS_ISSUER`、`ACCESS_AUDIENCE` を実装しています。本番で公開する際はスタッフ個人を許可リストに登録し、Cloudflare Accessで `/staff` とその配下を保護します。アプリも署名・発行元・対象アプリ・有効期限を検証します。公開画面のオリジンは `PUBLIC_ORIGIN` にHTTPSで設定し、`OTP_SECRET` と `DATABASE_URL` は環境ごとに設定します。テスト決済・テストメール閲覧はAccessモードでは無効です。

## 参照

- 公演情報・ゾーンの参考 [劇団ツインリーブス公演予約](https://sakura-seats.pages.dev/)
- 固定席・見切れ席の参考 [会場公式座席図](https://totsuka.hall-info.jp/seat.html) · [見切れ席の注記がある公式座席表](https://totsuka.hall-info.jp/file/hall_zaseki_2_2022.pdf)
- 画面設計 [Apple Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines/design-principles/)
- 公演イラストはImageGenで制作。雲上の城へ伸びる緑の豆の木と、赤いマフラーで登るジャックを、グワッシュと切り絵風の明るい絵本イラストに描きました。

<details>
<summary>公演イラストの生成プロンプト</summary>

> Create an original wide 3:2 children's picture-book illustration for the right half of a Japanese community musical theater ticket website, Jack and the Beanstalk. Graphic hand-painted gouache and layered linocut/cut-paper editorial illustration with subtle recycled-paper grain. A huge twisting emerald and fern-green magic beanstalk with large graceful leaves winds upward from a tiny storybook village, toward a terracotta and gold turreted castle floating on rounded pale clouds. A tiny child silhouette with a red scarf climbs in the lower middle. Strong unified graphic composition that reads at mobile size. Deep forest greens as the dark anchor, spring sage, golden yellow, coral brick red and warm off-white sky; bright welcoming daytime. The beanstalk and castle fill the image, oversized organic leaves frame the sides. Beautiful print-quality composed artwork only. Absolutely no lettering, typography, frame, UI, logo, watermark or photographic elements.

</details>
