import {
  api,
  dateTime,
  escapeHtml as h,
  notice,
  perform,
  yen,
} from "./common.js";

const main = document.querySelector("main");
const [, page, token] = location.pathname.split("/");

function screen(
  title,
  content,
  { back = "/", backLabel = "公演情報", narrow = false } = {},
) {
  document.title = title + " | ジャックと豆の木！？";
  main.innerHTML =
    '<section class="screen' +
    (narrow ? " narrow" : "") +
    '">' +
    '<a class="back" href="' +
    h(back) +
    '">← ' +
    h(backLabel) +
    "</a><h1>" +
    h(title) +
    "</h1>" +
    content +
    "</section>";
}

function focusHeading(container) {
  const heading = container.querySelector("h2, h1");
  if (heading) {
    heading.tabIndex = -1;
    heading.focus();
  }
}

function box() {
  return '<p data-feedback hidden role="alert"></p>';
}

async function order() {
  const base = "/api/order/" + token;
  const data = await api(base);
  screen(
    "購入内容",
    '<section class="panel stack order-receipt">' +
      (data.published
        ? "<h2>" + h(data.number) + "</h2>"
        : '<h2>ご購入ありがとうございます</h2><p class="receipt-number">注文番号 <strong>' +
          h(data.number) + "</strong></p>") +
      "<p>" +
      h(data.zone) +
      " ／ 大人 " +
      data.adults +
      "名・子供 " +
      data.children +
      '名</p><p class="total">' +
      yen(data.amount) +
      '</p></section><section id="ticket-list" class="panel stack"></section>' +
      '<dialog aria-labelledby="share-title"><h2 id="share-title">チケットを分配しますか？</h2>' +
      "<p>分配後は取り消せません。発行したURLを同行者にお渡しください。</p>" +
      box() +
      '<div class="actions"><button class="button" type="button" data-cancel autofocus>戻る</button>' +
      '<button class="button primary" type="button" data-confirm>分配する</button></div></dialog>',
    { back: "/history", backLabel: "購入履歴", narrow: true },
  );
  const list = document.querySelector("#ticket-list");
  const dialog = document.querySelector("dialog");
  let position;
  function tickets(result) {
    list.innerHTML =
      "<h2>入場チケット</h2>" +
      (result.published
        ? result.tickets
            .map((ticket) => {
              const heading =
                "<h3>" +
                h(ticket.seat) +
                ' <small class="muted">' +
                (ticket.child ? "子供" : "大人") +
                "</small></h3>";
              if (ticket.share_url) {
                const absolute = new URL(ticket.share_url, location.origin)
                  .href;
                return (
                  '<article class="ticket-card">' +
                  heading +
                  "<p>分配中" +
                  (ticket.checked ? " ／ 受付済み" : "") +
                  '</p><label>同行者用URL<input value="' +
                  h(absolute) +
                  '" readonly></label>' +
                  '<div class="actions"><button class="button" type="button" data-copy>URLをコピー</button></div><p role="status" hidden></p></article>'
                );
              }
              return (
                '<article class="ticket-card">' +
                heading +
                '<img src="' +
                h(ticket.qr_url) +
                '" alt="受付用QRコード" width="224" height="224">' +
                (ticket.checked
                  ? "<p>受付済み</p>"
                  : '<div class="actions"><button class="button" type="button" data-share="' +
                    ticket.position +
                    '">同行者に分配</button></div>') +
                "</article>"
              );
            })
            .join("")
        : "<p>ご購入が完了しました。座席番号と入場用QRコードは、座席公開時にメールでお知らせします。</p>" +
          "<p>座席公開 " +
          h(dateTime(result.publish_at)) +
          "</p>");
    list.querySelectorAll("[data-share]").forEach((button) =>
      button.addEventListener("click", () => {
        position = Number(button.dataset.share);
        notice(dialog.querySelector("[data-feedback]"), "");
        dialog.showModal();
      }),
    );
    list.querySelectorAll("[data-copy]").forEach((button) =>
      button.addEventListener("click", async () => {
        const input = button.closest("article").querySelector("input");
        const status = button.closest("article").querySelector("[role=status]");
        try {
          await navigator.clipboard.writeText(input.value);
          notice(status, "URLをコピーしました。");
        } catch {
          input.select();
          notice(status, "選択したURLをコピーしてください。");
        }
      }),
    );
  }
  tickets(data);
  dialog
    .querySelector("[data-cancel]")
    .addEventListener("click", () => dialog.close());
  const confirm = dialog.querySelector("[data-confirm]");
  confirm.addEventListener("click", () =>
    perform(confirm, dialog.querySelector("[data-feedback]"), async () => {
      await api(base + "/tickets/" + position + "/share", { confirmed: true });
      dialog.close();
      tickets(await api(base));
      focusHeading(list);
    }),
  );
}

async function ticket() {
  const data = await api("/api/ticket/" + token);
  screen(
    "入場チケット",
    '<section class="panel stack ticket-view"><p>ジャックと豆の木！？</p><h2>' +
      h(data.seat) +
      "</h2><p>5月4日（火・祝）15:00 開演<br>さくらプラザ・ホール</p>" +
      '<img class="ticket-qr" src="' +
      h(data.qr_url) +
      '" alt="入場時に提示するQRコード" width="224" height="224">' +
      "<p>" +
      (data.checked ? "受付済み" : "受付でこのQRコードをご提示ください。") +
      "</p></section>",
    { narrow: true },
  );
}

const pages = { order, ticket };
if (pages[page]) {
  main.innerHTML = '<div class="screen"><p role="status">読み込み中…</p></div>';
  Promise.resolve()
    .then(pages[page])
    .catch((error) =>
      screen(
        "ページを表示できません",
        '<p role="alert">' + h(error.message) + "</p>",
        { narrow: true },
      ),
    );
}
