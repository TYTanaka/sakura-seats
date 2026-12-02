import type { Ref } from "react";
import type { Party } from "./booking-api";

type BookingStep = "party" | "seats" | "information";
const steps: [BookingStep, string][] = [
  ["party", "人数選択"],
  ["seats", "座席エリア選択"],
  ["information", "情報入力"],
];

export function purchasePath(party: Party, step: "party" | "seats") {
  const query = new URLSearchParams({
    adults: String(party.adults),
    children: String(party.children),
  });
  if (step === "seats") query.set("step", "seats");
  return "/buy?" + query;
}

export function BookingHeading({ step, back, backLabel, headingRef }: {
  step: BookingStep;
  back: string;
  backLabel: string;
  headingRef?: Ref<HTMLHeadingElement>;
}) {
  return (
    <div className="booking-heading">
      <div>
        <a className="back" href={back}>← {backLabel}</a>
        <h1 tabIndex={-1} ref={headingRef}>{step === "information" ? "購入手続き" : "チケットを購入"}</h1>
      </div>
      <ol className="booking-progress" aria-label="購入手順">
        {steps.map(([id, label], index) => (
          <li key={id} aria-current={id === step ? "step" : undefined}><span>{index + 1}</span>{label}</li>
        ))}
      </ol>
    </div>
  );
}
