import { lazy, StrictMode, Suspense, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { yen } from "../assets/common.js";
import { availability, errorMessage, hasErrorCode, hold, newHoldRequestId } from "./booking-api";
import type { Availability, HoldSelection, Party, ZoneId } from "./booking-api";
import { BookingHeading, purchasePath } from "./booking-navigation";
import { Checkout } from "./checkout";
import { LoginForm } from "./login";
import "./booking.css";

const SeatMap = lazy(() => import("./seat-map"));
const prices = { adults: 2000, children: 1000 };
const defaultParty: Party = { adults: 1, children: 0 };
const ticketTypes = [
  { id: "adults", name: "大人" },
  { id: "children", name: "子供" },
] as const;

function PartyPicker({ party, onChange }: {
  party: Party;
  onChange: (id: keyof Party, delta: number) => void;
}) {
  const total = party.adults + party.children;

  return (
    <section className="booking-party panel" aria-labelledby="party-heading">
      <h2 id="party-heading">人数を選ぶ</h2>
      {ticketTypes.map(({ id, name }) => (
        <div className="counter" key={id}>
          <div><strong>{name}</strong><span>{yen(prices[id])}</span>
            {id === "children" && <small className="muted">小学生以下</small>}
          </div>
          <div className="counter-controls">
            <button className="button" type="button" aria-label={name + "を1名減らす"}
              disabled={party[id] === 0 || total === 1} onClick={() => onChange(id, -1)}>−</button>
            <output aria-label={name + "の人数"}>{party[id]}</output>
            <button className="button" type="button" aria-label={name + "を1名増やす"}
              disabled={total >= 8} onClick={() => onChange(id, 1)}>+</button>
          </div>
        </div>
      ))}
      <p className="booking-note">1回につき8名まで。一般席は、通路を挟まない横並びです。</p>
      <a className="button primary booking-continue" href={purchasePath(party, "seats")}
        onClick={() => history.replaceState(history.state, "", purchasePath(party, "party"))}>
        座席エリアを選ぶ <span aria-hidden="true">→</span>
      </a>
    </section>
  );
}

function partyFromSearch(search: URLSearchParams): Party | null {
  const adults = Number(search.get("adults") ?? NaN);
  const children = Number(search.get("children") ?? NaN);
  const total = adults + children;
  if (!Number.isInteger(adults) || !Number.isInteger(children) ||
    adults < 0 || children < 0 || total < 1 || total > 8) return null;
  return { adults, children };
}

function Buy() {
  const search = new URLSearchParams(location.search);
  const initialParty = partyFromSearch(search);
  const expired = search.has("expired");
  const choosingSeats = search.get("step") === "seats" && initialParty !== null && !expired;
  const [party, setParty] = useState<Party>(initialParty ?? defaultParty);
  const [inventory, setInventory] = useState<Availability | null>(null);
  const [selected, setSelected] = useState<ZoneId | null>(null);
  const [wheelchairChild, setWheelchairChild] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const [availabilityError, setAvailabilityError] = useState("");
  const [holdError, setHoldError] = useState("");
  const [holding, setHolding] = useState(false);
  const [loginFor, setLoginFor] = useState<HoldSelection | null>(null);
  const retry = useRef<HoldSelection | null>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const holdFeedback = useRef<HTMLParagraphElement>(null);
  const amount = party.adults * prices.adults + party.children * prices.children;
  const zone = inventory?.zones.find((zone) => zone.id === selected && zone.available);

  useEffect(() => {
    if (!choosingSeats) return;
    const controller = new AbortController();
    void availability(party, controller.signal)
      .then((result) => {
        if (!controller.signal.aborted) setInventory(result);
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setAvailabilityError(errorMessage(error));
      });
    return () => controller.abort();
  }, [choosingSeats, party, refresh]);

  useEffect(() => {
    function restorePage(event: PageTransitionEvent) {
      if (event.persisted) setHolding(false);
    }
    window.addEventListener("pageshow", restorePage);
    return () => window.removeEventListener("pageshow", restorePage);
  }, []);

  useEffect(() => {
    if (holdError) holdFeedback.current?.focus();
  }, [holdError]);

  function refreshAvailability() {
    setInventory(null);
    setAvailabilityError("");
    setRefresh((refresh) => refresh + 1);
  }

  async function reserve(selection: HoldSelection) {
    retry.current = selection;
    setHolding(true);
    setHoldError("");
    try {
      const result = await hold(selection);
      location.assign(result.url);
    } catch (error) {
      setHolding(false);
      if (hasErrorCode(error, "buyer_auth")) {
        setLoginFor(selection);
        return;
      }
      setHoldError(errorMessage(error));
      if (["conflict", "expired", "wrong_buyer"].some((code) => hasErrorCode(error, code))) {
        retry.current = null;
        refreshAvailability();
      }
    }
  }

  function continuePurchase() {
    if (!zone || holding) return;
    void reserve(retry.current ?? {
      ...party,
      zone: zone.id,
      wheelchair_child: zone.id === "W" && wheelchairChild,
      request_id: newHoldRequestId(),
    });
  }

  function closeLogin() {
    setLoginFor(null);
    title.current?.focus();
  }

  return (
    <div className="booking">
      <BookingHeading step={loginFor ? "information" : choosingSeats ? "seats" : "party"}
        back={loginFor ? purchasePath(party, "seats") : choosingSeats ? purchasePath(party, "party") : "/"}
        backLabel={loginFor ? "座席エリア選択" : choosingSeats ? "人数選択" : "公演情報"}
        headingRef={title} />
      {loginFor && <div className="flow booking-login">
        <LoginForm initialEmail={loginFor.expected_email} onCancel={closeLogin} onSuccess={(email) => {
          closeLogin();
          void reserve({ ...loginFor, expected_email: loginFor.expected_email ?? email });
        }} />
      </div>}
      <div hidden={loginFor !== null}>
        {expired && <p className="notice booking-notice" role="status">座席の確保期限が切れました。人数を確認し、座席エリアを選び直してください。</p>}
        {holdError && <p className="error booking-notice" role="alert" tabIndex={-1} ref={holdFeedback}>{holdError}</p>}
        <div className="booking-grid">
          {choosingSeats ? <div className="booking-map">
            <Suspense fallback={<p role="status">座席図を読み込んでいます…</p>}>
              <SeatMap zones={inventory?.zones ?? []} selected={zone?.id ?? null} disabled={!inventory?.open || holding}
                onSelect={(id) => {
                  if (id !== selected) retry.current = null;
                  setSelected(id);
                  setHoldError("");
                }} />
            </Suspense>
            {availabilityError && (
              <div className="booking-availability">
                <p role="alert">{availabilityError}</p>
                <button className="button" type="button" onClick={refreshAvailability}>空席を確認し直す</button>
              </div>
            )}
            <div className="booking-availability-status" aria-live="polite">
              {!inventory && !availabilityError && <p>空席を確認しています…</p>}
              {inventory && !inventory.open && <p>現在はチケットを販売していません。</p>}
              {inventory?.open && !inventory.zones.some((zone) => zone.available) && <p>この人数で選べる座席エリアがありません。人数選択に戻って変更できます。</p>}
            </div>
          </div> : <PartyPicker party={party} onChange={(id, delta) => {
            setParty((party) => ({ ...party, [id]: party[id] + delta }));
          }} />}
          <aside className="booking-summary panel" aria-labelledby="summary-heading">
            <h2 id="summary-heading">購入内容</h2>
            <div className="booking-show">
              <strong>ジャックと豆の木！？</strong>
              <p>5月4日（火・祝）15:00 開演</p>
            </div>
            <dl className="summary-lines">
              <div><dt>人数</dt><dd>大人 {party.adults}名 ／ 子供 {party.children}名</dd></div>
              {choosingSeats && <div><dt>座席エリア</dt><dd aria-live="polite">{zone?.name ?? "未選択"}</dd></div>}
            </dl>
            {selected === "W" && party.adults === 1 && party.children === 1 && (
              <label className="booking-wheelchair-type">車椅子席をご利用の方
                <select value={wheelchairChild ? "child" : "adult"} disabled={holding}
                  onChange={(event) => {
                    retry.current = null;
                    setWheelchairChild(event.target.value === "child");
                  }}>
                  <option value="adult">大人</option>
                  <option value="child">子供</option>
                </select>
              </label>
            )}
            <div className="booking-total"><span>合計</span><strong>{yen(amount)}</strong></div>
            {choosingSeats && <button className="button primary booking-continue" type="button" disabled={!zone || holding}
              aria-busy={holding} onClick={continuePurchase}>
              {holding ? "座席を確保しています…" : "情報入力へ進む"} <span aria-hidden="true">→</span>
            </button>}
          </aside>
        </div>
      </div>
    </div>
  );
}

const [, page, token] = location.pathname.split("/");
const checkout = page === "checkout";
document.title = `${checkout ? "購入手続き" : "チケットを購入"} | ジャックと豆の木！？`;
const main = document.querySelector("main");
if (main) {
  createRoot(main).render(
    <StrictMode>
      {checkout
        ? <div className="booking"><Checkout token={token} /></div>
        : <Buy />}
    </StrictMode>,
  );
}
