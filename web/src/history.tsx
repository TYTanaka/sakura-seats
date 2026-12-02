import { StrictMode, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { api, dateTime, yen } from "../assets/common.js";
import { errorMessage, hasErrorCode } from "./booking-api";
import { LoginForm } from "./login";

type Order = {
  number: string;
  amount: number;
  paid_at: string;
  zone: string;
  adults: number;
  children: number;
  url: string;
};

type History = { email: string; orders: Order[] };

function PurchaseHistory() {
  const [history, setHistory] = useState<History | null>(null);
  const [needsLogin, setNeedsLogin] = useState(false);
  const [error, setError] = useState("");
  const [loggingOut, setLoggingOut] = useState(false);
  const [reload, setReload] = useState(0);
  const ordersHeading = useRef<HTMLHeadingElement>(null);
  const focusOrdersAfterLogin = useRef(false);

  function refresh() {
    setHistory(null);
    setNeedsLogin(false);
    setError("");
    setReload((reload) => reload + 1);
  }

  useEffect(() => {
    const controller = new AbortController();
    void api("/api/history", undefined, { signal: controller.signal })
      .then((result: History) => {
        if (!controller.signal.aborted) setHistory(result);
      })
      .catch((error: unknown) => {
        if (controller.signal.aborted) return;
        if (hasErrorCode(error, "buyer_auth")) setNeedsLogin(true);
        else setError(errorMessage(error));
      });
    return () => controller.abort();
  }, [reload]);

  useEffect(() => {
    function restore(event: PageTransitionEvent) {
      if (event.persisted) refresh();
    }
    function recheckSession() {
      if (history && document.visibilityState === "visible") refresh();
    }
    window.addEventListener("pageshow", restore);
    document.addEventListener("visibilitychange", recheckSession);
    return () => {
      window.removeEventListener("pageshow", restore);
      document.removeEventListener("visibilitychange", recheckSession);
    };
  }, [history]);

  useEffect(() => {
    if (history && focusOrdersAfterLogin.current) {
      ordersHeading.current?.focus();
      focusOrdersAfterLogin.current = false;
    }
  }, [history]);

  async function logout() {
    setError("");
    setLoggingOut(true);
    try {
      await api("/api/auth/logout", {});
      refresh();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setLoggingOut(false);
    }
  }

  return (
    <section className="screen narrow">
      <a className="back" href="/">← 公演情報</a><h1>購入履歴</h1>
      {error && <p className="error" role="alert">{error}</p>}
      {needsLogin ? <LoginForm onSuccess={() => {
        focusOrdersAfterLogin.current = true;
        refresh();
      }} /> : history ? (
        <section className="panel stack" aria-labelledby="orders-heading">
          <h2 ref={ordersHeading} tabIndex={-1} id="orders-heading">購入したチケット</h2>
          <p className="signed-in-email">{history.email}</p>
          {history.orders.length > 0 ? <ul className="order-list">
            {history.orders.map((order) => <li key={order.url}>
              <a href={order.url}>
                <strong>{order.number}</strong><span>{yen(order.amount)}</span>
                <small>{dateTime(order.paid_at)} ／ {order.zone} ／ {order.adults + order.children}名</small>
              </a>
            </li>)}
          </ul> : <p>このメールアドレスでの購入はありません。別のアドレスで購入した場合は、ログアウトして購入時のアドレスでログインしてください。</p>}
          <div className="actions">
            <button className="button text" type="button" disabled={loggingOut} onClick={() => void logout()}>
              {loggingOut ? "ログアウトしています…" : "ログアウト"}
            </button>
          </div>
        </section>
      ) : error ? <button className="button" type="button" onClick={refresh}>購入履歴を読み込み直す</button>
        : <p role="status">購入履歴を読み込んでいます…</p>}
    </section>
  );
}

document.title = "購入履歴 | ジャックと豆の木！？";
const main = document.querySelector("main");
if (main) createRoot(main).render(<StrictMode><PurchaseHistory /></StrictMode>);
