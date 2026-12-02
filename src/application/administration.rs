use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    domain::{CAREGIVER_SEATS, Seat, ZONES, allocate, is_contiguous},
    infrastructure::{
        documents::{QR_PREFIX, scan_photo, ticket_pdf},
        security::{fingerprint, is_token, token},
        store::{Mail, Order, Schedule, Session, Settings, Status},
    },
};

use super::{
    App, EVENT_START, Fault, Result,
    checkout::{claimed, ensure_visible, groups_in},
    event_time, zone_name,
};

#[derive(Deserialize)]
pub struct SeatChange {
    pub enabled: bool,
}

#[derive(Deserialize)]
pub struct Approval {
    pub revision: String,
}

#[derive(Deserialize)]
pub struct MoveSeats {
    pub seats: Vec<String>,
    pub reason: String,
    pub purchaser_agreed: bool,
}

#[derive(Serialize)]
pub struct StaffOrder {
    pub id: i64,
    pub number: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub zone: String,
    pub count: i16,
    pub tickets: Vec<StaffTicket>,
}

#[derive(Serialize)]
pub struct StaffTicket {
    pub position: i16,
    pub seat_id: String,
    pub seat: String,
    pub checked: bool,
}

#[derive(Serialize)]
pub struct Dashboard {
    pub demo: bool,
    pub settings: Settings,
    pub paid_orders: usize,
    pub seats_sold: i32,
    pub live_holds: usize,
    pub seats_for_sale: usize,
}

#[derive(Serialize)]
pub struct Assignment {
    pub number: String,
    pub zone: String,
    pub seats: Vec<String>,
}

#[derive(Serialize)]
pub struct Preview {
    pub allocations: Vec<Assignment>,
    pub revision: String,
}

#[derive(Serialize)]
pub struct Scan {
    pub seat: String,
    pub already_checked: bool,
    pub number: String,
    pub at: DateTime<Utc>,
}

impl App {
    pub async fn dashboard(&self) -> Result<Dashboard> {
        let mut session = self.session().await?;
        let orders = session.active_orders().await?;
        let paid: Vec<_> = orders
            .iter()
            .filter(|order| order.status == Status::Paid)
            .collect();
        let result = Dashboard {
            demo: self.demo,
            settings: session.settings.clone(),
            paid_orders: paid.len(),
            seats_sold: paid
                .iter()
                .map(|order| i32::from(order.adults + order.children))
                .sum(),
            live_holds: orders.len() - paid.len(),
            seats_for_sale: session
                .seats()
                .await?
                .iter()
                .filter(|seat| seat.for_sale())
                .count(),
        };
        session.commit().await?;
        Ok(result)
    }

    pub async fn staff_orders(&self, term: &str) -> Result<Vec<StaffOrder>> {
        if term.len() > 120 {
            return Err(Fault::invalid("検索条件が長すぎます。"));
        }
        let mut session = self.session().await?;
        let seats = session.seats().await?;
        let mut display = Vec::new();
        for order in session.search_orders(term.trim()).await? {
            let mut tickets = Vec::new();
            for ticket in session.tickets(order.id).await? {
                let seat = seats
                    .iter()
                    .find(|seat| seat.id == ticket.seat_id)
                    .ok_or_else(|| Fault::internal("seat missing"))?;
                tickets.push(StaffTicket {
                    position: ticket.position,
                    seat_id: seat.id.clone(),
                    seat: seat.display_name(),
                    checked: ticket.checked_at.is_some(),
                });
            }
            display.push(StaffOrder {
                id: order.id,
                number: order.number(),
                count: order.adults + order.children,
                name: order.name.unwrap_or_default(),
                email: order.email.unwrap_or_default(),
                phone: order.phone.unwrap_or_default(),
                zone: zone_name(&order.zone).into(),
                tickets,
            });
        }
        session.commit().await?;
        Ok(display)
    }

    pub async fn staff_seats(&self) -> Result<Vec<Seat>> {
        let mut session = self.session().await?;
        let seats = session.seats().await?;
        session.commit().await?;
        Ok(seats)
    }

    pub async fn change_seat(&self, actor: &str, id: &str, change: SeatChange) -> Result<()> {
        let mut session = self.session().await?;
        if session.settings.approved_at.is_some() && session.settings.published_at.is_none() {
            return Err(Fault::conflict(
                "承認済みの座席を変更するには、先に販売設定を保存し直してください。",
            ));
        }
        let mut seats = session.seats().await?;
        let seat = seats
            .iter_mut()
            .find(|seat| seat.id == id)
            .ok_or_else(Fault::hidden)?;
        if seat.blocked_view {
            return Err(Fault::conflict("見切れ席は販売対象に設定できません。"));
        }
        seat.enabled = change.enabled;
        let active = session.active_orders().await?;
        let occupied = session.seats_in_use().await?;
        if !change.enabled
            && (occupied.iter().any(|seat| seat == id) || claimed(&active).contains(id))
        {
            return Err(Fault::conflict("確保済みの座席です。"));
        }
        if session.settings.published_at.is_none() && assignments(&seats, &active).is_err() {
            return Err(Fault::conflict(
                "変更すると確保済みの連席を維持できません。",
            ));
        }
        session.set_seat(id, change.enabled).await?;
        session
            .audit(
                actor,
                "seat_availability",
                &format!("{id}:{}", change.enabled),
            )
            .await?;
        session.commit().await?;
        Ok(())
    }

    pub async fn schedule(&self, actor: &str, input: Schedule) -> Result<()> {
        let start = event_time(EVENT_START);
        if input
            .sales_start
            .zip(input.sales_end)
            .is_some_and(|(start, end)| start >= end)
            || input.sales_end.is_some_and(|sales_end| sales_end >= start)
            || input.publish_at.is_some_and(|publish| {
                publish >= start || input.sales_end.is_none_or(|end| end > publish)
            })
        {
            return Err(Fault::invalid(
                "販売開始、販売締切、座席公開、開演の順で日時を設定してください。",
            ));
        }
        let mut session = self.session().await?;
        if session.settings.published_at.is_some() {
            return Err(Fault::conflict("座席の公開後は販売日時を変更できません。"));
        }
        session.set_schedule(input).await?;
        session
            .audit(actor, "schedule", "販売・座席公開日時を保存")
            .await?;
        session.commit().await?;
        Ok(())
    }

    pub async fn preview(&self) -> Result<Preview> {
        let mut session = self.session().await?;
        check_before_approval(&session)?;
        let orders = session.active_orders().await?;
        if orders.iter().any(|order| order.status == Status::Held) {
            return Err(Fault::conflict(
                "決済中の座席確保が終了してから確認してください。",
            ));
        }
        let seats = session.seats().await?;
        let planned = assignments(&seats, &orders)?;
        let allocations = orders
            .iter()
            .map(|order| Assignment {
                number: order.number(),
                zone: zone_name(&order.zone).into(),
                seats: planned
                    .get(&order.id)
                    .into_iter()
                    .flatten()
                    .map(|seat| seat.display_name())
                    .collect(),
            })
            .collect();
        let revision = self.preview_revision(&session, &planned)?;
        session.commit().await?;
        Ok(Preview {
            allocations,
            revision,
        })
    }

    pub async fn approve_publication(&self, actor: &str, request: Approval) -> Result<()> {
        let mut session = self.session().await?;
        check_before_approval(&session)?;
        if session.settings.publish_at.is_none() {
            return Err(Fault::invalid("座席公開日時を設定してください。"));
        }
        let orders = session.active_orders().await?;
        if orders.iter().any(|order| order.status == Status::Held) {
            return Err(Fault::conflict(
                "決済中の座席確保が終了してから承認してください。",
            ));
        }
        let seats = session.seats().await?;
        let planned = assignments(&seats, &orders)?;
        if self.preview_revision(&session, &planned)? != request.revision {
            return Err(Fault::conflict(
                "日時または座席が変更されました。割り当てを確認し直してください。",
            ));
        }
        session.approve().await?;
        session
            .audit(actor, "approve", "座席割り当てを承認")
            .await?;
        session.commit().await?;
        self.publish_if_due().await
    }

    fn preview_revision(
        &self,
        session: &Session,
        plan: &BTreeMap<i64, Vec<&Seat>>,
    ) -> Result<String> {
        let planned: Vec<_> = plan
            .iter()
            .map(|(order, seats)| {
                (
                    *order,
                    seats.iter().map(|seat| &seat.id).collect::<Vec<_>>(),
                )
            })
            .collect();
        let snapshot = serde_json::to_string(&(
            session.settings.sales_end,
            session.settings.publish_at,
            planned,
        ))
        .map_err(Fault::internal)?;
        Ok(fingerprint(
            &self.otp_secret,
            "assignment-preview",
            &snapshot,
        ))
    }

    pub async fn publish_if_due(&self) -> Result<()> {
        let mut session = self.session().await?;
        if session.settings.published_at.is_some()
            || session.settings.approved_at.is_none()
            || session
                .settings
                .publish_at
                .is_none_or(|date| date > session.now)
        {
            session.commit().await?;
            return Ok(());
        }
        let orders = session.active_orders().await?;
        if orders.iter().any(|order| order.status == Status::Held) {
            return Err(Fault::conflict("決済中の座席確保が終了していません。"));
        }
        let seats = session.seats().await?;
        let plans = assignments(&seats, &orders)?;
        for order in &orders {
            let mut pdf = Vec::new();
            let assigned = plans
                .get(&order.id)
                .ok_or_else(|| Fault::internal("paid order missing assignment"))?;
            for (index, seat) in assigned.iter().enumerate() {
                let qr = token();
                session
                    .create_ticket(
                        order.id,
                        index as i16 + 1,
                        &seat.id,
                        index >= order.adults as usize,
                        &qr,
                    )
                    .await?;
                pdf.push((seat.print_name(), qr));
            }
            self.seat_mail(
                &mut session,
                order,
                &pdf,
                "座席番号・入場チケット",
                &format!("publish:{}", order.id),
            )
            .await?;
        }
        session.mark_published().await?;
        session
            .audit("scheduler", "publish", "座席番号を一斉公開")
            .await?;
        session.commit().await?;
        Ok(())
    }

    async fn seat_mail(
        &self,
        session: &mut Session,
        order: &Order,
        tickets: &[(String, String)],
        subject: &str,
        key: &str,
    ) -> Result<()> {
        let email = order
            .email
            .as_deref()
            .ok_or_else(|| Fault::internal("paid order missing email"))?;
        let attachment = ticket_pdf(&order.number(), tickets).map_err(Fault::internal)?;
        let body = format!(
            "{} の座席番号と入場用QRコードをご案内します。\n\n{}/order/{}\n\n当日は受付でQRコードを提示してください。",
            order.number(),
            self.origin,
            order.order_token
        );
        session
            .queue_mail(key, email, subject, &body, Some(&attachment))
            .await?;
        Ok(())
    }

    pub async fn move_seats(&self, actor: &str, id: i64, request: MoveSeats) -> Result<()> {
        let reason = request.reason.trim();
        if reason.is_empty() || reason.chars().count() > 200 {
            return Err(Fault::invalid("座席を変更する理由を入力してください。"));
        }
        let mut session = self.session().await?;
        if session.settings.published_at.is_none() {
            return Err(Fault::hidden());
        }
        let order = session.order(id).await?.ok_or_else(Fault::hidden)?;
        let tickets = session.tickets(id).await?;
        if tickets.is_empty()
            || tickets.len() != request.seats.len()
            || tickets.iter().any(|ticket| ticket.checked_at.is_some())
        {
            return Err(Fault::conflict(
                "人数が合わないか、すでに受付済みの座席が含まれています。",
            ));
        }
        let old: HashSet<&str> = tickets
            .iter()
            .map(|ticket| ticket.seat_id.as_str())
            .collect();
        let target: HashSet<&str> = request.seats.iter().map(String::as_str).collect();
        if old == target || target.len() != tickets.len() {
            return Err(Fault::invalid(
                "現在とは異なる座席を、人数分入力してください。",
            ));
        }
        let catalog = session.seats().await?;
        let selected = request
            .seats
            .iter()
            .map(|id| {
                catalog
                    .iter()
                    .find(|seat| &seat.id == id && seat.for_sale())
                    .ok_or_else(|| Fault::invalid("販売対象の座席IDを入力してください。"))
            })
            .collect::<Result<Vec<_>>>()?;
        let current_zones: HashSet<_> = catalog
            .iter()
            .filter(|seat| old.contains(seat.id.as_str()))
            .map(|seat| seat.zone.as_str())
            .collect();
        if selected
            .iter()
            .any(|seat| !current_zones.contains(seat.zone.as_str()))
            && !request.purchaser_agreed
        {
            return Err(Fault::conflict(
                "別のゾーンに変更するには購入者の了承が必要です。",
            ));
        }
        if order.zone == "W" {
            let mut pair = selected
                .iter()
                .map(|seat| seat.id.as_str())
                .collect::<Vec<_>>();
            pair.sort_unstable();
            let valid = match pair.as_slice() {
                ["WC-1"] | ["WC-2"] => true,
                [companion, "WC-1"] => *companion == CAREGIVER_SEATS[0],
                [companion, "WC-2"] => *companion == CAREGIVER_SEATS[1],
                _ => false,
            };
            if !valid {
                return Err(Fault::invalid(
                    "車椅子席と対応するDゾーンの介護者席を指定してください。",
                ));
            }
        } else if selected.iter().any(|seat| seat.zone == "W")
            || !is_contiguous(&selected)
            || selected.iter().any(|seat| seat.zone != selected[0].zone)
        {
            return Err(Fault::invalid(
                "通路をまたがない同じゾーンの連席を指定してください。",
            ));
        }
        if session
            .seats_in_use()
            .await?
            .iter()
            .any(|seat| target.contains(seat.as_str()) && !old.contains(seat.as_str()))
        {
            return Err(Fault::conflict(
                "ほかの注文で使用されている座席があります。",
            ));
        }
        let mut vacant = selected
            .iter()
            .filter(|seat| !old.contains(seat.id.as_str()));
        let mut pdf = Vec::new();
        for ticket in &tickets {
            let seat = if target.contains(ticket.seat_id.as_str()) {
                selected
                    .iter()
                    .find(|seat| seat.id == ticket.seat_id)
                    .copied()
                    .ok_or_else(Fault::hidden)?
            } else {
                let seat = *vacant.next().ok_or_else(Fault::hidden)?;
                session.move_ticket(ticket.id, &seat.id).await?;
                seat
            };
            pdf.push((seat.print_name(), ticket.qr_token.clone()));
        }
        self.seat_mail(
            &mut session,
            &order,
            &pdf,
            "座席変更のお知らせ",
            &format!("move:{}", token()),
        )
        .await?;
        session
            .audit(
                actor,
                "move_seats",
                &format!("{} {} {}", order.number(), request.seats.join(" "), reason),
            )
            .await?;
        session.commit().await?;
        Ok(())
    }

    pub async fn scan(&self, actor: &str, scanned: &str) -> Result<Scan> {
        let qr = scanned
            .trim()
            .strip_prefix(QR_PREFIX)
            .ok_or_else(Fault::hidden)?;
        if !is_token(qr) {
            return Err(Fault::hidden());
        }
        let mut session = self.session().await?;
        let ticket = session
            .ticket_by_token(qr, false)
            .await?
            .ok_or_else(Fault::hidden)?;
        let response = self.admit(&mut session, actor, ticket).await?;
        session.commit().await?;
        Ok(response)
    }

    pub async fn scan_from_photo(&self, actor: &str, photo: Vec<u8>) -> Result<Scan> {
        let code = tokio::task::spawn_blocking(move || scan_photo(&photo))
            .await
            .map_err(Fault::internal)?
            .ok_or_else(|| {
                Fault::invalid("QRコードを読み取れませんでした。明るい場所で撮り直してください。")
            })?;
        self.scan(actor, &code).await
    }

    pub async fn manual_check_in(&self, actor: &str, order: i64, position: i16) -> Result<Scan> {
        let mut session = self.session().await?;
        let ticket = session
            .tickets(order)
            .await?
            .into_iter()
            .find(|ticket| ticket.position == position)
            .ok_or_else(Fault::hidden)?;
        let response = self.admit(&mut session, actor, ticket).await?;
        session.commit().await?;
        Ok(response)
    }

    async fn admit(
        &self,
        session: &mut Session,
        actor: &str,
        ticket: crate::infrastructure::store::Ticket,
    ) -> Result<Scan> {
        if session.settings.published_at.is_none() {
            return Err(Fault::hidden());
        }
        if !self.demo {
            ensure_visible(session.now)?;
        }
        let order = session
            .order(ticket.order_id)
            .await?
            .ok_or_else(Fault::hidden)?;
        let seat = session
            .seats()
            .await?
            .into_iter()
            .find(|seat| seat.id == ticket.seat_id)
            .ok_or_else(Fault::hidden)?;
        let checked = session.check_in(ticket.id).await?;
        if checked {
            session
                .audit(
                    actor,
                    "check_in",
                    &format!("{} {}", order.number(), seat.id),
                )
                .await?;
        }
        Ok(Scan {
            seat: seat.display_name(),
            already_checked: !checked,
            number: order.number(),
            at: ticket.checked_at.unwrap_or(session.now),
        })
    }

    pub async fn demo_mail(&self) -> Result<Vec<Mail>> {
        if !self.demo {
            return Err(Fault::hidden());
        }
        let mut session = self.session().await?;
        let response = session.mail().await?;
        session.commit().await?;
        Ok(response)
    }

    pub async fn demo_attachment(&self, id: i64) -> Result<Vec<u8>> {
        if !self.demo {
            return Err(Fault::hidden());
        }
        let mut session = self.session().await?;
        let response = session.attachment(id).await?.ok_or_else(Fault::hidden)?;
        session.commit().await?;
        Ok(response)
    }
}

fn check_before_approval(session: &Session) -> Result<()> {
    if session.settings.published_at.is_some() {
        return Err(Fault::conflict("座席番号を公開済みです。"));
    }
    if session
        .settings
        .sales_end
        .is_none_or(|end| end > session.now)
    {
        return Err(Fault::conflict("販売締切後に座席を割り当てられます。"));
    }
    Ok(())
}

fn assignments<'a>(seats: &'a [Seat], orders: &[Order]) -> Result<BTreeMap<i64, Vec<&'a Seat>>> {
    let special = claimed(orders);
    let mut result = BTreeMap::new();
    for (zone, _) in ZONES {
        if zone != "W" {
            let groups = groups_in(orders, zone);
            let usable = seats.iter().filter(|seat| {
                seat.zone == zone && seat.for_sale() && !special.contains(seat.id.as_str())
            });
            let planned = allocate(usable, &groups)
                .ok_or_else(|| Fault::conflict("確保済みの連席を割り当てられません。"))?;
            result.extend(planned);
        }
    }
    for order in orders.iter().filter(|order| order.zone == "W") {
        let planned = order
            .special_seats
            .iter()
            .map(|id| {
                seats
                    .iter()
                    .find(|seat| &seat.id == id && seat.for_sale())
                    .ok_or_else(|| Fault::conflict("確保済みの専用席を割り当てられません。"))
            })
            .collect::<Result<Vec<_>>>()?;
        result.insert(order.id, planned);
    }
    Ok(result)
}
