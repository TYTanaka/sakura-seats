import { useEffect, useRef, useState } from "react";
import type { FormEvent, ReactNode } from "react";
import { api, dateTime, yen } from "../assets/common.js";
import { errorMessage, hasErrorCode, redirectIfExpired } from "./booking-api";
import type { CheckoutDetails } from "./booking-api";
import { BookingHeading, purchasePath } from "./booking-navigation";
import { LoginForm } from "./login";

type Contact = { name: string; phone: string };
const emptyContact: Contact = { name: "", phone: "" };

function needsLogin(error: unknown) {
  return hasErrorCode(error, "buyer_auth") || hasErrorCode(error, "wrong_buyer");
}

export function Checkout({ token }: { token: string }) {
  const base = "/api/checkout/" + token;
  const [order, setOrder] = useState<CheckoutDetails | null>(null);
  const [draft, setDraft] = useState<Contact>(emptyContact);
  const [email, setEmail] = useState("");
  const [loginMessage, setLoginMessage] = useState("");
  const [error, setError] = useState("");
  const [reload, setReload] = useState(0);

  function handleFailure(error: unknown) {
    if (redirectIfExpired(error)) return true;
    if (needsLogin(error)) {
      setLoginMessage(errorMessage(error));
      setOrder(null);
      return true;
    }
    return false;
  }

  useEffect(() => {
    const controller = new AbortController();
    void api(base, undefined, { signal: controller.signal })
      .then((result: CheckoutDetails) => {
        if (controller.signal.aborted) return;
        if (result.order_url) location.replace(result.order_url);
        else {
          setEmail(result.email);
          setOrder(result);
        }
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted && !handleFailure(error)) setError(errorMessage(error));
      });
    return () => controller.abort();
  }, [base, reload]);

  let content: ReactNode;
  if (loginMessage) {
    content = <div className="flow booking-login">
      <p className="notice" role="status">{loginMessage}</p>
      <LoginForm initialEmail={email} onSuccess={() => {
        setLoginMessage("");
        setReload((reload) => reload + 1);
      }} />
    </div>;
  } else if (error) {
    content = <div className="stack booking-login">
      <p className="error" role="alert">{error}</p>
      <button className="button" type="button" onClick={() => {
        setError("");
        setReload((reload) => reload + 1);
      }}>購入内容を読み込み直す</button>
    </div>;
  } else if (order) {
    content = <CheckoutForm base={base} order={order} draft={draft} onDraft={setDraft} handleFailure={handleFailure} />;
  } else {
    content = <p role="status">購入内容を読み込んでいます…</p>;
  }

  return <>
    <BookingHeading step="information" back={order ? purchasePath(order, "seats") : "/buy"}
      backLabel={order ? "座席エリア選択" : "人数選択"} />
    {content}
  </>;
}

function CheckoutForm({ base, order, draft, onDraft, handleFailure }: {
  base: string;
  order: CheckoutDetails;
  draft: Contact;
  onDraft: (contact: Contact) => void;
  handleFailure: (error: unknown) => boolean;
}) {
  const [payment, setPayment] = useState(order.contact_saved);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, [payment]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const values = new FormData(event.currentTarget);
    setError("");
    setBusy(true);
    try {
      if (payment) {
        const result: { url: string } = await api(base + "/pay", { consent: values.has("consent") });
        location.replace(result.url);
        return;
      }
      const contact = { name: String(values.get("name")), phone: String(values.get("phone")) };
      onDraft(contact);
      await api(base + "/contact", contact);
      setPayment(true);
      setBusy(false);
    } catch (error) {
      if (!handleFailure(error)) setError(errorMessage(error));
      setBusy(false);
    }
  }

  return (
    <div className="flow checkout-grid">
      <section className="panel booking-form" aria-labelledby="checkout-step">
        <h2 ref={heading} tabIndex={-1} id="checkout-step">{payment ? "お支払い" : "購入者情報を入力"}</h2>
        <form key={String(payment)} className="fields" onSubmit={(event) => void submit(event)}>
          {payment ? <>
            <p>テスト決済です。カード情報の入力や課金はありません。</p>
            <p>購入者都合によるキャンセルはできません。</p>
            <label className="booking-consent"><input type="checkbox" name="consent" required />購入条件を確認しました</label>
          </> : <>
            <label>氏名<input name="name" autoComplete="name" maxLength={80} required defaultValue={draft.name} /></label>
            <div className="verified-email-field">
              <label>メールアドレス
                <input className="verified-email" name="email" type="email" value={order.email} readOnly
                  aria-describedby="verified-email-note" />
              </label>
              <small className="muted" id="verified-email-note">ログインに使用したメールアドレスです。</small>
            </div>
            <label>電話番号<input name="phone" type="tel" autoComplete="tel" maxLength={25} required defaultValue={draft.phone} /></label>
          </>}
          {error && <p className="error" role="alert">{error}</p>}
          <div className="actions">
            <button className="button primary booking-continue" aria-busy={busy} disabled={busy}>
              {busy ? "処理しています…" : payment ? "テスト決済で購入する" : "お支払いへ進む"} <span aria-hidden="true">→</span>
            </button>
          </div>
        </form>
      </section>
      <aside className="panel booking-summary" aria-labelledby="checkout-summary">
        <h2 id="checkout-summary">購入内容</h2>
        <dl className="summary-lines">
          <div><dt>人数</dt><dd>大人 {order.adults}名 ／ 子供 {order.children}名</dd></div>
          <div><dt>座席エリア</dt><dd>{order.zone}</dd></div>
          {payment && <div><dt>メールアドレス</dt><dd>{order.email}</dd></div>}
          <div><dt>座席公開</dt><dd>{dateTime(order.publish_at)}</dd></div>
        </dl>
        <div className="booking-total"><span>合計</span><strong>{yen(order.amount)}</strong></div>
      </aside>
    </div>
  );
}
