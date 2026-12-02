use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    domain::{CAREGIVER_SEATS, Group, Party, Seat, ZONES, allocate},
    infrastructure::{
        security::{fingerprint, is_token, token},
        store::{Buyer, Order, Session, Settings, Status},
    },
};

use super::{App, EVENT_END, EVENT_START, Fault, Result, event_time, zone_name};

#[derive(Deserialize)]
pub struct HoldRequest {
    #[serde(flatten)]
    pub party: Party,
    pub zone: String,
    #[serde(default)]
    pub wheelchair_child: bool,
    pub request_id: String,
    pub expected_email: Option<String>,
}

#[derive(Deserialize)]
pub struct Contact {
    pub name: String,
    pub phone: String,
}

#[derive(Deserialize)]
pub struct PaymentConsent {
    pub consent: bool,
}

#[derive(Serialize)]
pub struct ZoneAvailability {
    id: &'static str,
    name: &'static str,
    available: bool,
}

#[derive(Serialize)]
pub struct Availability {
    open: bool,
    demo: bool,
    zones: Vec<ZoneAvailability>,
    settings: Settings,
}

#[derive(Serialize)]
pub struct CheckoutDetails {
    pub adults: i16,
    pub children: i16,
    pub zone: String,
    pub amount: i32,
    pub email: String,
    pub contact_saved: bool,
    pub order_url: Option<String>,
    pub publish_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Serialize)]
pub struct Link {
    pub url: String,
}

impl App {
    pub async fn availability(&self, party: Party) -> Result<Availability> {
        let count = party
            .total()
            .ok_or_else(|| Fault::invalid("人数は1〜8名で選んでください。"))?;
        let mut session = self.session().await?;
        let open = self.sales_open(&session);
        let seats = session.seats().await?;
        let orders = session.active_orders().await?;
        let zones = ZONES
            .into_iter()
            .map(|(id, name)| ZoneAvailability {
                id,
                name,
                available: open && seats_for_request(&seats, &orders, id, count).is_some(),
            })
            .collect();
        let settings = session.settings.clone();
        session.commit().await?;
        Ok(Availability {
            open,
            demo: self.demo,
            zones,
            settings,
        })
    }

    fn sales_open(&self, session: &Session) -> bool {
        self.demo
            && session.settings.published_at.is_none()
            && session
                .settings
                .sales_start
                .is_none_or(|start| start <= session.now)
            && session
                .settings
                .sales_end
                .is_none_or(|end| end > session.now)
            && session.now < event_time(EVENT_START)
    }

    pub async fn hold(
        &self,
        request: HoldRequest,
        client: &str,
        login: Option<&str>,
    ) -> Result<Link> {
        let count = request
            .party
            .total()
            .ok_or_else(|| Fault::invalid("人数は1〜8名で選んでください。"))?;
        if !ZONES.iter().any(|(id, _)| *id == request.zone) || (request.zone == "W" && count > 2) {
            return Err(Fault::invalid("人数に合ったゾーンを選んでください。"));
        }
        if !is_token(&request.request_id) {
            return Err(Fault::invalid("購入手続きをやり直してください。"));
        }
        let mut session = self.session().await?;
        let buyer = self.require_buyer(&mut session, login).await?;
        if request
            .expected_email
            .as_ref()
            .is_some_and(|email| email != &buyer.email)
        {
            return Err(Fault::wrong_buyer());
        }
        if let Some((key, status, owner)) = session.hold_by_request(&request.request_id).await? {
            if owner != buyer.id {
                return Err(Fault::wrong_buyer());
            }
            session.commit().await?;
            return if status == Status::Expired {
                Err(Fault::expired())
            } else {
                Ok(Link {
                    url: format!("/checkout/{key}"),
                })
            };
        }
        self.limit(&mut session, "hold", client, 45).await?;
        if !self.sales_open(&session) {
            session.commit().await?;
            return Err(Fault::conflict("現在はチケットを販売していません。"));
        }
        let seats = session.seats().await?;
        let orders = session.active_orders().await?;
        let Some(mut special) = seats_for_request(&seats, &orders, &request.zone, count) else {
            session.commit().await?;
            return Err(Fault::conflict(
                "選んだ人数の席を確保できませんでした。別のゾーンをお選びください。",
            ));
        };
        if request.zone == "W"
            && request.party.adults == 1
            && request.party.children == 1
            && request.wheelchair_child
        {
            special.reverse();
        }
        let key = token();
        session
            .new_hold(
                &key,
                &token(),
                &buyer,
                &request.request_id,
                &request.zone,
                request.party,
                &special,
            )
            .await?;
        session.commit().await?;
        Ok(Link {
            url: format!("/checkout/{key}"),
        })
    }

    pub async fn checkout(&self, key: &str, login: Option<&str>) -> Result<CheckoutDetails> {
        let mut session = self.session().await?;
        let buyer = self.require_buyer(&mut session, login).await?;
        let order = lookup_hold(&mut session, key, &buyer).await?;
        let details = CheckoutDetails {
            adults: order.adults,
            children: order.children,
            zone: zone_name(&order.zone).into(),
            amount: order.party().price(),
            email: buyer.email,
            contact_saved: order.name.is_some() && order.phone.is_some(),
            order_url: (order.status == Status::Paid)
                .then(|| format!("/order/{}", order.order_token)),
            publish_at: session.settings.publish_at,
        };
        session.commit().await?;
        Ok(details)
    }

    pub async fn checkout_contact(
        &self,
        key: &str,
        contact: Contact,
        login: Option<&str>,
    ) -> Result<()> {
        let name = contact.name.trim();
        let phone: String = contact
            .phone
            .trim()
            .chars()
            .map(normalize_phone_character)
            .collect();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(Fault::invalid("氏名を入力してください。"));
        }
        let digits = phone.chars().filter(char::is_ascii_digit).count();
        if !(8..=15).contains(&digits)
            || phone.len() > 25
            || !phone
                .chars()
                .all(|character| character.is_ascii_digit() || " +()-".contains(character))
        {
            return Err(Fault::invalid("電話番号を確認してください。"));
        }
        let mut session = self.session().await?;
        let buyer = self.require_buyer(&mut session, login).await?;
        let order = lookup_hold(&mut session, key, &buyer).await?;
        if order.status != Status::Held {
            return Err(Fault::conflict("この注文は確定しています。"));
        }
        session.set_contact(order.id, name, &phone).await?;
        session.commit().await?;
        Ok(())
    }

    pub async fn demo_pay(
        &self,
        key: &str,
        consent: PaymentConsent,
        login: Option<&str>,
    ) -> Result<Link> {
        if !self.demo {
            return Err(Fault::unavailable("決済サービスを準備中です。"));
        }
        if !consent.consent {
            return Err(Fault::invalid("購入条件をご確認ください。"));
        }
        let mut session = self.session().await?;
        let buyer = self.require_buyer(&mut session, login).await?;
        let order = lookup_hold(&mut session, key, &buyer).await?;
        let url = format!("/order/{}", order.order_token);
        if order.status == Status::Held {
            if order.name.is_none() || order.phone.is_none() {
                return Err(Fault::invalid("先に購入者情報を入力してください。"));
            }
            let idempotency = format!("beanstalk-2027:order:{}", order.id);
            let confirmation = format!("demo:{}", order.id);
            session
                .register_payment(&order, &idempotency, &confirmation)
                .await?;
            let body = format!(
                "{} のご購入が完了しました。\n{} 円\n\n{}{}\n\n座席番号と入場用QRコードは座席公開後にお知らせします。",
                order.number(),
                order.party().price(),
                self.origin,
                url
            );
            session
                .queue_mail(
                    &format!("paid:{}", order.id),
                    &buyer.email,
                    "チケット購入完了",
                    &body,
                    None,
                )
                .await?;
        }
        session.commit().await?;
        Ok(Link { url })
    }

    pub(super) async fn limit(
        &self,
        session: &mut Session,
        scope: &str,
        value: &str,
        limit: i32,
    ) -> Result<()> {
        let key = fingerprint(&self.otp_secret, scope, value);
        if !session.rate_limit(&key, limit).await? {
            return Err(Fault::throttled());
        }
        Ok(())
    }
}

pub(super) fn normalize_email(input: &str) -> Result<String> {
    let invalid = || Fault::invalid("メールアドレスを確認してください。");
    let email = input.trim();
    let (local, domain) = email.split_once('@').ok_or_else(invalid)?;
    if email.len() > 254
        || local.is_empty()
        || local.len() > 64
        || !local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_\x60{|}~".contains(&byte))
        || !domain.contains('.')
        || !domain.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return Err(invalid());
    }
    Ok(format!("{local}@{}", domain.to_ascii_lowercase()))
}

fn normalize_phone_character(character: char) -> char {
    match character {
        '０'..='９' => {
            char::from_u32(character as u32 - '０' as u32 + '0' as u32).unwrap_or(character)
        }
        '－' | '‐' | '−' => '-',
        '＋' => '+',
        '（' => '(',
        '）' => ')',
        '　' => ' ',
        _ => character,
    }
}

async fn lookup_hold(session: &mut Session, key: &str, buyer: &Buyer) -> Result<Order> {
    if !is_token(key) {
        return Err(Fault::hidden());
    }
    let order = session.held_order(key).await?.ok_or_else(Fault::hidden)?;
    if order.buyer_id.is_some_and(|id| id != buyer.id) {
        return Err(Fault::wrong_buyer());
    }
    if order.status != Status::Paid
        && (order.status != Status::Held || order.expires_at <= session.now)
    {
        return Err(Fault::expired());
    }
    if order.email_verified_at.is_none() || order.email.as_deref() != Some(buyer.email.as_str()) {
        return Err(Fault::wrong_buyer());
    }
    Ok(order)
}

pub(super) fn ensure_visible(now: chrono::DateTime<chrono::Utc>) -> Result<()> {
    if now >= event_time(EVENT_END) {
        Err(Fault::hidden())
    } else {
        Ok(())
    }
}

pub(super) fn groups_in(orders: &[Order], zone: &str) -> Vec<Group> {
    orders
        .iter()
        .filter(|order| order.zone == zone)
        .filter_map(|order| {
            order.party().total().map(|count| Group {
                order: order.id,
                count,
            })
        })
        .collect()
}

pub(super) fn claimed(orders: &[Order]) -> HashSet<&str> {
    orders
        .iter()
        .flat_map(|order| order.special_seats.iter().map(String::as_str))
        .collect()
}

pub(super) fn seats_for_request(
    seats: &[Seat],
    orders: &[Order],
    zone: &str,
    count: usize,
) -> Option<Vec<String>> {
    let occupied = claimed(orders);
    let available = |zone: &str| -> Vec<&Seat> {
        seats
            .iter()
            .filter(|seat| {
                seat.zone == zone && seat.for_sale() && !occupied.contains(seat.id.as_str())
            })
            .collect()
    };
    if zone != "W" {
        let mut groups = groups_in(orders, zone);
        groups.push(Group {
            order: i64::MAX,
            count,
        });
        return allocate(available(zone), &groups).map(|_| Vec::new());
    }
    if count > 2 {
        return None;
    }
    for wheelchair in available("W") {
        if count == 1 {
            return Some(vec![wheelchair.id.clone()]);
        }
        let companion = CAREGIVER_SEATS[usize::try_from(wheelchair.seat_no - 1).ok()?];
        if available("D").iter().any(|seat| seat.id == companion)
            && allocate(
                available("D")
                    .into_iter()
                    .filter(|seat| seat.id != companion),
                &groups_in(orders, "D"),
            )
            .is_some()
        {
            return Some(vec![wheelchair.id.clone(), companion.into()]);
        }
    }
    None
}
