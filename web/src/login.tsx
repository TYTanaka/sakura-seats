import { useEffect, useId, useRef, useState } from "react";
import type { FormEvent } from "react";
import { api } from "../assets/common.js";
import { errorMessage } from "./booking-api";

type Challenge = { challenge: string; email: string; demo: boolean };

export function LoginForm({ initialEmail = "", onSuccess, onCancel }: {
  initialEmail?: string;
  onSuccess: (email: string) => void;
  onCancel?: () => void;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const [email, setEmail] = useState(initialEmail);
  const [sent, setSent] = useState<Challenge | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const enteringCode = sent !== null;

  useEffect(() => {
    heading.current?.focus();
  }, [enteringCode]);

  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  async function send(address: string) {
    const result: Challenge = await api("/api/auth/request", { email: address });
    setEmail(result.email);
    setSent(result);
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const values = new FormData(event.currentTarget);
    void run(async () => {
      if (!sent) {
        await send(email);
        return;
      }
      const result: { email: string } = await api("/api/auth/verify", {
        challenge: sent.challenge,
        code: values.get("code"),
      });
      onSuccess(result.email);
    });
  }

  function leaveCodeStep(after?: () => void) {
    void run(async () => {
      if (sent) await api("/api/auth/cancel", {});
      setSent(null);
      after?.();
    });
  }

  return (
    <section className="panel booking-form" aria-labelledby={id}>
      <h2 id={id} tabIndex={-1} ref={heading}>{sent ? "確認コードを入力" : "メールアドレスでログイン"}</h2>
      <form className="fields" onSubmit={submit} aria-busy={busy}>
        {sent ? <>
          <p role="status" key={sent.challenge}>{sent.email} に6桁のコードを送りました。</p>
          <label>確認コード<input key={sent.challenge} name="code" autoComplete="one-time-code" inputMode="numeric"
            maxLength={6} pattern="[0-9]{6}" required readOnly={busy} /></label>
          {sent.demo && <a className="demo-link" href="/staff#mail" target="_blank" rel="noopener">テストメールを確認（別タブ）</a>}
        </> : <label>メールアドレス<input name="email" type="email" autoComplete="email"
          maxLength={254} required readOnly={busy} value={email} onChange={(event) => setEmail(event.target.value)} /></label>}
        {error && <p className="error" role="alert">{error}</p>}
        <div className="actions">
          <button className="button primary" disabled={busy}>{busy ? "処理しています…" : sent ? "ログインする" : "確認コードを送る"}</button>
          {sent && <>
            <button className="button text" type="button" disabled={busy} onClick={() => void run(() => send(sent.email))}>コードを再送</button>
            <button className="button text" type="button" disabled={busy} onClick={() => leaveCodeStep()}>アドレスを修正</button>
          </>}
          {onCancel && <button className="button text" type="button" disabled={busy} onClick={() => leaveCodeStep(onCancel)}>座席エリア選択に戻る</button>}
        </div>
      </form>
    </section>
  );
}
