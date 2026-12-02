import { api, dateTime, escapeHtml as h, notice, perform } from "./common.js";

const content = document.querySelector("#staff-content");
const feedback = document.querySelector("#staff-error");
const nativeDetector = window.BarcodeDetector;
let stream;
let version = 0;

function stopCamera() {
  stream?.getTracks().forEach((track) => track.stop());
  stream = undefined;
}

function checked(result) {
  return (
    (result.already_checked ? "受付済み" : "受付完了") +
    " ／ " +
    result.seat +
    " ／ " +
    result.number
  );
}

function scanForm() {
  content.innerHTML =
    '<div class="stack"><h2>入場受付</h2><p id="scan-feedback" hidden role="status"></p>' +
    '<div class="actions"><button class="button primary" type="button" id="camera" hidden>カメラで読み取る</button>' +
    '<button class="button" type="button" id="camera-stop" hidden>カメラを停止</button></div>' +
    '<video id="scanner" muted playsinline hidden width="480" height="360"></video>' +
    '<form id="scan-photo" class="fields"><label>QRコードの写真<input type="file" name="photo" accept="image/jpeg,image/png,image/webp" capture="environment" required></label>' +
    '<div class="actions"><button class="button">写真を読み取る</button><a class="button text" href="#orders">注文を検索</a></div></form></div>';
  const versionAtStart = version;
  const result = document.querySelector("#scan-feedback");
  const video = document.querySelector("#scanner");
  const camera = document.querySelector("#camera");
  const stop = document.querySelector("#camera-stop");
  const status = (scan) =>
    notice(result, checked(scan), scan.already_checked ? "error" : "notice");
  if (nativeDetector && navigator.mediaDevices) camera.hidden = false;
  stop.addEventListener("click", () => {
    stopCamera();
    video.hidden = true;
    stop.hidden = true;
    camera.hidden = false;
  });
  camera.addEventListener("click", () =>
    perform(camera, feedback, async () => {
      const detector = new nativeDetector({ formats: ["qr_code"] });
      const feed = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: { ideal: "environment" } },
        audio: false,
      });
      if (version !== versionAtStart) {
        for (const track of feed.getTracks()) track.stop();
        return;
      }
      stream = feed;
      video.srcObject = feed;
      video.hidden = false;
      await video.play();
      stop.hidden = false;
      camera.hidden = true;
      let previous = "";
      let lastDetection = 0;
      async function loop() {
        if (stream !== feed || version !== versionAtStart) return;
        try {
          const code = (await detector.detect(video))[0]?.rawValue;
          if (code) {
            lastDetection = Date.now();
            if (code !== previous) {
              previous = code;
              status(await api("/staff/api/scan", { code }));
            }
          } else if (Date.now() - lastDetection > 900) {
            previous = "";
          }
        } catch (error) {
          notice(feedback, error.message, "error");
        }
        setTimeout(loop, 220);
      }
      loop();
    }),
  );
  document.querySelector("#scan-photo").addEventListener("submit", (event) => {
    event.preventDefault();
    const file = new FormData(event.currentTarget).get("photo");
    perform(event.submitter, feedback, async () => {
      if (!file.size || file.size > 6_000_000)
        throw new Error("6 MB以下の写真を選んでください。");
      status(await api("/staff/api/scan/photo", file));
    });
  });
}

async function orderSearch() {
  content.innerHTML =
    '<div class="stack"><h2>注文検索</h2><form id="find-orders" class="fields">' +
    '<label>注文番号・氏名・メールアドレス・電話番号<input name="q" maxlength="120"></label>' +
    '<div class="actions"><button class="button primary">検索</button></div></form><div id="orders" class="staff-results"></div></div>';
  const form = document.querySelector("#find-orders");
  const list = document.querySelector("#orders");
  async function load(query) {
    const orders = await api("/staff/api/orders", { q: query });
    list.innerHTML = orders.length
      ? orders
          .map(
            (order) =>
              "<article><h3>" +
              h(order.number) +
              " ／ " +
              h(order.name) +
              "</h3><p>" +
              h(order.zone) +
              " ／ " +
              order.count +
              "名</p>" +
              "<p>" +
              h(order.email) +
              " ／ " +
              h(order.phone) +
              "</p>" +
              (order.tickets.length
                ? order.tickets
                    .map(
                      (ticket) =>
                        '<div class="checkin"><span>' +
                        h(ticket.seat) +
                        " <small>" +
                        h(ticket.seat_id) +
                        "</small></span>" +
                        (ticket.checked
                          ? "<strong>受付済み</strong>"
                          : '<button data-admit="' +
                            order.id +
                            "/" +
                            ticket.position +
                            '" class="button">受付する</button>') +
                        "</div>",
                    )
                    .join("") +
                  '<details><summary>座席を変更</summary><form class="staff-form" data-move="' +
                  order.id +
                  '">' +
                  '<label>新しい座席ID（カンマ区切り）<input name="seats" required value="' +
                  h(order.tickets.map((ticket) => ticket.seat_id).join(", ")) +
                  '"></label>' +
                  '<label>変更理由<input name="reason" maxlength="200" required></label>' +
                  '<label class="check"><input type="checkbox" name="agreed">別ゾーンの場合は購入者の了承を得た</label>' +
                  '<div class="actions"><button class="button">変更して通知</button></div></form></details>'
                : "<p>座席公開前</p>") +
              "</article>",
          )
          .join("")
      : "<p>該当する注文はありません。</p>";
    list.querySelectorAll("[data-admit]").forEach((button) =>
      button.addEventListener("click", () =>
        perform(button, feedback, async () => {
          const [id, position] = button.dataset.admit.split("/");
          const result = await api(
            "/staff/api/orders/" + id + "/tickets/" + position + "/admit",
            {},
          );
          await load(query);
          notice(feedback, checked(result));
        }),
      ),
    );
    list.querySelectorAll("[data-move]").forEach((move) =>
      move.addEventListener("submit", (event) => {
        event.preventDefault();
        const fields = new FormData(move);
        perform(event.submitter, feedback, async () => {
          await api("/staff/api/orders/" + move.dataset.move + "/seats", {
            seats: fields
              .get("seats")
              .split(",")
              .map((item) => item.trim()),
            reason: fields.get("reason"),
            purchaser_agreed: fields.has("agreed"),
          });
          await load(query);
          notice(feedback, "座席を変更しました。");
        });
      }),
    );
  }
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const query = new FormData(form).get("q");
    perform(event.submitter, feedback, () => load(query));
  });
  await load("");
}

function toJstInput(value) {
  if (!value) return "";
  return new Date(new Date(value).getTime() + 9 * 60 * 60 * 1000)
    .toISOString()
    .slice(0, 16);
}

async function sales() {
  const data = await api("/staff/api/dashboard");
  content.innerHTML =
    '<div class="stack"><h2>販売・座席公開</h2><div class="metric-row">' +
    '<div class="metric">販売対象<strong>' +
    data.seats_for_sale +
    '席</strong></div><div class="metric">購入確定<strong>' +
    data.seats_sold +
    '席</strong></div><div class="metric">手続き中<strong>' +
    data.live_holds +
    "組</strong></div></div>" +
    '<form class="fields" id="schedule"><div class="calendar-fields">' +
    [
      ["sales_start", "販売開始"],
      ["sales_end", "販売締切"],
      ["publish_at", "座席公開"],
    ]
      .map(
        ([key, name]) =>
          "<label>" +
          name +
          '<input type="datetime-local" name="' +
          key +
          '" value="' +
          toJstInput(data.settings[key]) +
          '"' +
          (data.settings.published_at ? " disabled" : "") +
          "></label>",
      )
      .join("") +
    '</div><p class="muted">日時は日本時間です。</p>' +
    (data.settings.published_at
      ? "<p>公開済み ／ " + h(dateTime(data.settings.published_at)) + "</p>"
      : '<div class="actions"><button class="button primary">日時を保存</button>' +
        (data.demo
          ? '<button type="button" class="button" id="close-demo">テスト販売を締め切る</button>'
          : "") +
        "</div>") +
    "</form>" +
    (data.settings.published_at
      ? ""
      : '<div class="actions"><button class="button" id="preview">割り当てを確認</button></div>' +
        '<div class="stack" id="assignment" hidden></div>') +
    (data.settings.approved_at && !data.settings.published_at
      ? "<p>承認済み。設定日時に公開します。</p>"
      : "") +
    "</div>";
  document.querySelector("#schedule").addEventListener("submit", (event) => {
    event.preventDefault();
    const entries = new FormData(event.currentTarget);
    const payload = Object.fromEntries(
      [...entries].map(([key, value]) => [
        key,
        value ? value + ":00+09:00" : null,
      ]),
    );
    perform(event.submitter, feedback, async () => {
      await api("/staff/api/schedule", payload);
      await sales();
      notice(feedback, "日時を保存しました。");
    });
  });
  const demo = document.querySelector("#close-demo");
  demo?.addEventListener("click", () =>
    perform(demo, feedback, async () => {
      const now = new Date().toISOString();
      await api("/staff/api/schedule", {
        sales_start: data.settings.sales_start,
        sales_end: now,
        publish_at: now,
      });
      await sales();
      notice(feedback, "テスト販売を締め切りました。割り当てを確認できます。");
    }),
  );
  const preview = document.querySelector("#preview");
  preview?.addEventListener("click", () =>
    perform(preview, feedback, async () => {
      const { allocations, revision } = await api("/staff/api/preview");
      const target = document.querySelector("#assignment");
      target.hidden = false;
      target.innerHTML =
        "<h3>割り当て結果</h3>" +
        (allocations.length
          ? '<div class="table-wrap"><table><thead><tr><th scope="col">注文</th>' +
            '<th scope="col">ゾーン</th><th scope="col">座席</th></tr></thead><tbody>' +
            allocations
              .map(
                (row) =>
                  "<tr><td>" +
                  h(row.number) +
                  "</td><td>" +
                  h(row.zone) +
                  "</td><td>" +
                  row.seats.map(h).join("、") +
                  "</td></tr>",
              )
              .join("") +
            "</tbody></table></div>"
          : "<p>確定済みの注文はありません。</p>") +
        '<div class="actions"><button class="button primary" id="approve">割り当てを承認</button></div>';
      const approve = document.querySelector("#approve");
      approve.addEventListener("click", () =>
        perform(approve, feedback, async () => {
          await api("/staff/api/approve", { revision });
          await sales();
          notice(feedback, "割り当てを承認しました。");
        }),
      );
    }),
  );
}

async function seatManagement() {
  const seats = await api("/staff/api/seats");
  content.innerHTML =
    '<div class="stack"><h2>座席管理</h2><label>ゾーン<select id="seat-filter">' +
    [...new Set(seats.map((seat) => seat.zone))]
      .sort()
      .map(
        (zone) =>
          '<option value="' +
          h(zone) +
          '">' +
          h(zone === "W" ? "車椅子席" : zone) +
          "</option>",
      )
      .join("") +
    "</select></label>" +
    '<div class="table-wrap"><table><thead><tr><th scope="col">座席ID</th><th scope="col">状態</th>' +
    '<th scope="col">販売対象</th></tr></thead><tbody></tbody></table></div></div>';
  const filter = document.querySelector("#seat-filter");
  const body = document.querySelector("tbody");
  function render() {
    body.innerHTML = seats
      .filter((seat) => seat.zone === filter.value)
      .map(
        (seat) =>
          '<tr><th scope="row">' +
          h(seat.id) +
          "</th><td>" +
          (seat.blocked_view
            ? "見切れ席"
            : seat.enabled
              ? "販売対象"
              : "除外中") +
          "</td><td>" +
          (seat.blocked_view
            ? "除外"
            : '<button class="button" data-seat="' +
              h(seat.id) +
              '">' +
              (seat.enabled ? "除外する" : "販売する") +
              "</button>") +
          "</td></tr>",
      )
      .join("");
    body.querySelectorAll("[data-seat]").forEach((button) =>
      button.addEventListener("click", () =>
        perform(button, feedback, async () => {
          const seat = seats.find((item) => item.id === button.dataset.seat);
          await api("/staff/api/seats/" + seat.id, { enabled: !seat.enabled });
          seat.enabled = !seat.enabled;
          render();
          notice(feedback, seat.id + " の販売設定を更新しました。");
          body.querySelector('[data-seat="' + seat.id + '"]').focus();
        }),
      ),
    );
  }
  filter.addEventListener("change", render);
  render();
}

async function mail() {
  const items = await api("/staff/api/mail");
  content.innerHTML =
    '<div class="stack"><h2>テストメール</h2><div class="actions">' +
    '<button class="button" type="button" id="refresh-mail">更新</button></div>' +
    (items.length
      ? '<div class="staff-results">' +
        items
          .map(
            (item) =>
              "<article><h3>" +
              h(item.subject) +
              "</h3><p>" +
              h(item.recipient) +
              " ／ " +
              h(dateTime(item.created_at)) +
              '</p><pre class="mail-body">' +
              h(item.body) +
              "</pre>" +
              (item.has_attachment
                ? '<a class="button" href="/staff/api/mail/' +
                  item.id +
                  '/attachment">チケットPDFを保存</a>'
                : "") +
              "</article>",
          )
          .join("") +
        "</div>"
      : "<p>受信したテストメールはありません。</p>") +
    "</div>";
  document
    .querySelector("#refresh-mail")
    .addEventListener("click", (event) =>
      perform(event.currentTarget, feedback, mail),
    );
}

const pages = {
  entry: scanForm,
  orders: orderSearch,
  sales,
  seats: seatManagement,
  mail,
};
async function page() {
  stopCamera();
  version += 1;
  const segment = location.hash.slice(1);
  const active = Object.hasOwn(pages, segment) ? segment : "entry";
  notice(feedback, "");
  document.querySelectorAll(".staff-nav a").forEach((link) => {
    if (link.hash === "#" + active) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  });
  try {
    await pages[active]();
  } catch (error) {
    notice(feedback, error.message, "error");
  }
}

api("/staff/api/dashboard")
  .then((result) => {
    document.querySelector("[data-demo]").hidden = !result.demo;
    return page();
  })
  .catch((error) => notice(feedback, error.message, "error"));
window.addEventListener("hashchange", page);
window.addEventListener("pagehide", stopCamera);
