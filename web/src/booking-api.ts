import { api } from "../assets/common.js";

export type Party = { adults: number; children: number };
export type ZoneId = "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H" | "I" | "W";
export type Zone = { id: ZoneId; name: string; available: boolean };
export type Availability = { open: boolean; zones: Zone[] };
export type CheckoutDetails = Party & {
  zone: string;
  amount: number;
  email: string;
  contact_saved: boolean;
  order_url: string | null;
  publish_at: string | null;
};

export function availability(party: Party, signal: AbortSignal): Promise<Availability> {
  const query = new URLSearchParams({
    adults: String(party.adults),
    children: String(party.children),
  });
  return api("/api/availability?" + query, undefined, { signal });
}

export type HoldSelection = Party & {
  zone: ZoneId;
  wheelchair_child: boolean;
  request_id: string;
  expected_email?: string;
};

export function newHoldRequestId() {
  return Array.from(crypto.getRandomValues(new Uint8Array(32)), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function hold(selection: HoldSelection): Promise<{ url: string }> {
  return api("/api/hold", selection);
}

export function errorMessage(error: unknown) {
  return error instanceof Error && "status" in error
    ? error.message
    : "通信できませんでした。もう一度お試しください。";
}

export function redirectIfExpired(error: unknown) {
  if (hasErrorCode(error, "expired")) {
    location.replace("/buy?expired=1");
    return true;
  }
  return false;
}

export function hasErrorCode(error: unknown, code: string) {
  return error instanceof Error && "code" in error && error.code === code;
}
