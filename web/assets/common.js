const formatter = new Intl.NumberFormat("ja-JP");
const jpTime = new Intl.DateTimeFormat("ja-JP", {
  timeZone: "Asia/Tokyo",
  year: "numeric",
  month: "long",
  day: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

export const yen = (value) => formatter.format(value) + "円";
export const dateTime = (value) =>
  value ? jpTime.format(new Date(value)) : "未定";
export const escapeHtml = (value) =>
  String(value ?? "").replace(
    /[&<>"']/g,
    (character) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&#39;",
      })[character],
  );

export async function api(path, body, options = {}) {
  const method = options.method || (body === undefined ? "GET" : "POST");
  const isBlob = body instanceof Blob;
  const headers =
    method === "GET"
      ? {}
      : {
          "Content-Type": isBlob
            ? body.type || "image/jpeg"
            : "application/json",
        };
  const response = await fetch(path, {
    method,
    headers,
    cache: "no-store",
    body: body === undefined ? undefined : isBlob ? body : JSON.stringify(body),
    signal: options.signal,
  });
  if (response.status === 204) return null;
  const result = await response.json().catch(() => ({}));
  if (!response.ok) {
    const error = new Error(
      result.message || "処理できませんでした。時間をおいてお試しください。",
    );
    error.code = result.code;
    error.status = response.status;
    throw error;
  }
  return result;
}

export function notice(container, message, kind = "notice") {
  container.textContent = message;
  container.className = kind;
  container.hidden = !message;
  if (message && kind === "error") {
    container.tabIndex = -1;
    container.focus();
  }
}

export async function perform(button, errorBox, action) {
  if (button.disabled) return;
  const label = button.textContent;
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  notice(errorBox, "");
  try {
    await action();
  } catch (error) {
    if (error.code === "expired") {
      location.replace("/buy?expired=1");
    } else {
      notice(
        errorBox,
        error.message || "通信できませんでした。もう一度お試しください。",
        "error",
      );
    }
  } finally {
    button.disabled = false;
    button.removeAttribute("aria-busy");
    button.textContent = label;
  }
}
