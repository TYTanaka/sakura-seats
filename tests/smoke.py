"""Exercise an isolated Docker Compose project with an empty demo database."""

import concurrent.futures
import datetime
import http.cookiejar
import json
import re
import secrets
import struct
import sys
import urllib.error
import urllib.request
import zlib


BASE = sys.argv[1].rstrip("/")
EMAIL = "demo-buyer@example.test"


def browser():
    return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))


def request(path, data=None, client=None):
    if isinstance(data, bytes):
        body, headers = data, {"Content-Type": "image/png"}
    else:
        body = json.dumps(data).encode() if data is not None else None
        headers = {"Content-Type": "application/json"} if body else {}
    req = urllib.request.Request(BASE + path, data=body, headers=headers)
    try:
        open_request = client.open if client else urllib.request.urlopen
        response = open_request(req, timeout=20)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        content = response.read()
        if response.headers.get_content_type() == "application/json":
            content = json.loads(content) if content else None
        return response.status, content


def ok(path, data=None, client=None):
    status, result = request(path, data, client)
    assert 200 <= status < 300, (path, status, result)
    return result


def concurrent_calls(fn):
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as threads:
        return list(threads.map(fn, range(2)))


def last_code(email):
    messages = ok("/staff/api/mail")
    latest = next(mail for mail in messages if mail["recipient"] == email and mail["subject"] == "メール確認コード")
    return re.search(r"\b[0-9]{6}\b", latest["body"]).group()


def login_code(client, email):
    sent = ok("/api/auth/request", {"email": email}, client)
    return {"challenge": sent["challenge"], "code": last_code(email)}


def pay(hold_url, client):
    ok("/api" + hold_url + "/contact", {"name": "検証用", "phone": "09012345678"}, client)
    payments = concurrent_calls(lambda _: ok("/api" + hold_url + "/pay", {"consent": True}, client))
    assert payments[0] == payments[1]
    return payments[0]["url"]


def render_pdf_qr(pdf):
    """Rasterize the square modules on page one, leaving a four-module quiet zone."""
    page = pdf.split(b"stream\n", 1)[1].split(b"endstream", 1)[0]
    points = {(int(x) // 5, int(y) // 5) for x, y in re.findall(rb"^(\d+) (\d+) 5 5 re$", page, re.M)}
    left, right = min(x for x, _ in points), max(x for x, _ in points)
    top, bottom = max(y for _, y in points), min(y for _, y in points)
    assert right - left == top - bottom
    scale = 6
    side = (right - left + 1 + 8) * scale
    rows = bytearray()
    for y in range(side):
        rows.append(0)
        rows.extend(0 if (left + x // scale - 4, top - y // scale + 4) in points else 255 for x in range(side))

    def chunk(key, data):
        return struct.pack(">I", len(data)) + key + data + struct.pack(">I", zlib.crc32(key + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def main():
    ok("/health")
    dashboard = ok("/staff/api/dashboard")
    assert dashboard["paid_orders"] == 0 and dashboard["settings"]["sales_end"] is None, (
        "Use a fresh isolated demo project for this test"
    )
    seats = ok("/staff/api/seats")
    assert sum(seat["zone"] != "W" for seat in seats) == 451
    assert sum(seat["blocked_view"] for seat in seats) == 24
    assert sum(seat["zone"] == "D" for seat in seats) == 46
    for seat in seats:
        if seat["zone"] == "E" and seat["id"] not in {"1F-14-01", "1F-14-02"}:
            ok("/staff/api/seats/" + seat["id"], {"enabled": False})
    last_pair = {"adults": 2, "children": 0, "zone": "E"}
    attempts = [{**last_pair, "request_id": secrets.token_hex(32)} for _ in range(2)]
    assert request("/api/hold", attempts[0])[0] == 401
    assert request("/api/history")[0] == 401

    buyer = browser()
    original_code = login_code(buyer, EMAIL)
    other_buyer = browser()
    assert request("/api/auth/verify", original_code, other_buyer)[0] == 400
    code = login_code(buyer, EMAIL)
    assert request("/api/auth/verify", original_code, buyer)[0] == 400
    wrong = "000001" if code["code"] == "000000" else "000000"
    assert request("/api/auth/verify", {**code, "code": wrong}, buyer)[0] == 400
    assert ok("/api/auth/verify", code, buyer)["email"] == EMAIL
    assert request("/api/auth/verify", code, buyer)[0] == 400

    other_email = "other-buyer@example.test"
    waiting_code = login_code(other_buyer, other_email)
    reservations = concurrent_calls(lambda index: request("/api/hold", attempts[index], buyer))
    assert sorted(code for code, _ in reservations) == [200, 409]
    winner = next(index for index, (status, _) in enumerate(reservations) if status == 200)
    hold_url = reservations[winner][1]["url"]
    assert ok("/api/hold", attempts[winner], buyer)["url"] == hold_url
    assert ok("/api/auth/verify", waiting_code, other_buyer)["email"] == other_email
    assert request("/api/hold", {**last_pair, "request_id": secrets.token_hex(32)}, other_buyer)[0] == 409
    assert ok("/api/history", client=other_buyer)["email"] == other_email
    assert request("/api/hold", attempts[winner], other_buyer)[0] == 403
    assert request("/api" + hold_url)[0] == 401
    assert request("/api" + hold_url, client=other_buyer)[0] == 403
    assert request("/api" + hold_url + "/pay", {"consent": True}, buyer)[0] == 400

    ok("/api/auth/logout", {}, buyer)
    assert request("/api" + hold_url, client=buyer)[0] == 401
    assert request("/api/history", client=buyer)[0] == 401
    ok("/api/auth/verify", login_code(buyer, EMAIL), buyer)
    assert ok("/api" + hold_url, client=buyer)["email"] == EMAIL
    first_order = pay(hold_url, buyer)
    assert not ok("/api" + first_order)["published"]

    wheelchair = ok("/api/hold", {"adults": 1, "children": 1, "zone": "W", "wheelchair_child": True,
                                  "request_id": secrets.token_hex(32)}, buyer)
    second_order = pay(wheelchair["url"], buyer)
    assert second_order != first_order
    history = ok("/api/history", client=buyer)
    assert {order["url"] for order in history["orders"]} == {first_order, second_order}
    assert ok("/api/history", client=other_buyer)["orders"] == []
    assert ok("/api" + first_order, client=other_buyer)["number"]

    now = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(seconds=2)
    timestamp = now.isoformat()
    ok("/staff/api/schedule", {"sales_start": None, "sales_end": timestamp, "publish_at": timestamp})
    preview = ok("/staff/api/preview")
    assert len(preview["allocations"]) == 2
    assert request("/staff/api/approve", {"revision": "stale"})[0] == 409
    ok("/staff/api/approve", {"revision": preview["revision"]})
    first = ok("/api" + first_order)
    second = ok("/api" + second_order)
    assert [ticket["seat"] for ticket in first["tickets"]] == ["1階 14列 1番", "1階 14列 2番"]
    assert second["tickets"][1]["child"] and "車椅子席" in second["tickets"][1]["seat"]
    original = first["tickets"][0]["qr_url"]
    original_svg = ok(original)
    assert b"<svg" in original_svg
    share_path = "/api" + first_order + "/tickets/1/share"
    assert request(share_path, {"confirmed": False})[0] == 400
    recipient = ok(share_path, {"confirmed": True})
    assert recipient == ok(share_path, {"confirmed": True})
    assert request(original)[0] == 404
    shared = ok("/api" + recipient["url"])
    assert ok(shared["qr_url"]) == original_svg

    notifications = ok("/staff/api/mail")
    publication = next(mail for mail in notifications if mail["has_attachment"] and first["number"] in mail["body"])
    pdf = ok(f'/staff/api/mail/{publication["id"]}/attachment')
    assert pdf.startswith(b"%PDF-1.4") and b"/Count 2" in pdf
    assert sum(mail["subject"] == "チケット購入完了" for mail in notifications) == 2
    assert sum(mail["subject"] == "座席番号・入場チケット" for mail in notifications) == 2
    staff_orders = ok("/staff/api/orders", {})
    staff_order = next(order for order in staff_orders if order["number"] == first["number"])
    new_selection = {"seats": ["1F-14-06", "1F-14-07"], "reason": "検証", "purchaser_agreed": False}
    assert request(f'/staff/api/orders/{staff_order["id"]}/seats', new_selection)[0] == 409
    ok(f'/staff/api/orders/{staff_order["id"]}/seats', {**new_selection, "purchaser_agreed": True})
    assert ok("/api" + recipient["url"])["seat"] == "1階 14列 6番"
    printed_qr = render_pdf_qr(pdf)
    scans = concurrent_calls(lambda _: ok("/staff/api/scan/photo", printed_qr))
    assert sorted(scan["already_checked"] for scan in scans) == [False, True]
    assert all(scan["seat"] == "1階 14列 6番" for scan in scans)
    print("OK: email login, session and order isolation, idempotent holds and payments, publication, PDF, sharing, seat moves, admission")


if __name__ == "__main__":
    main()
