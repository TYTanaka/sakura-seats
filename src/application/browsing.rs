use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    domain::Seat,
    infrastructure::{
        documents,
        security::{is_token, token},
        store::{Order, Session, Ticket},
    },
};

use super::{
    App, Fault, Result,
    checkout::{Link, ensure_visible},
    zone_name,
};

#[derive(Deserialize)]
pub struct ShareRequest {
    pub confirmed: bool,
}

#[derive(Serialize)]
pub struct OrderSummary {
    pub number: String,
    pub adults: i16,
    pub children: i16,
    pub amount: i32,
    pub zone: String,
    pub paid_at: Option<DateTime<Utc>>,
    pub url: String,
}

#[derive(Serialize)]
pub struct PurchaseHistory {
    email: String,
    orders: Vec<OrderSummary>,
}

impl From<&Order> for OrderSummary {
    fn from(order: &Order) -> Self {
        Self {
            number: order.number(),
            adults: order.adults,
            children: order.children,
            amount: order.party().price(),
            zone: zone_name(&order.zone).into(),
            paid_at: order.paid_at,
            url: format!("/order/{}", order.order_token),
        }
    }
}

#[derive(Serialize)]
pub struct OrderView {
    #[serde(flatten)]
    summary: OrderSummary,
    publish_at: Option<DateTime<Utc>>,
    published: bool,
    tickets: Vec<TicketView>,
}

#[derive(Serialize)]
pub struct TicketView {
    pub position: i16,
    pub seat: String,
    pub child: bool,
    pub checked: bool,
    pub qr_url: Option<String>,
    pub share_url: Option<String>,
}

impl App {
    pub async fn history(&self, login: Option<&str>) -> Result<PurchaseHistory> {
        let mut session = self.session().await?;
        ensure_visible(session.now)?;
        let buyer = self.require_buyer(&mut session, login).await?;
        let orders = session
            .by_email(&buyer.email)
            .await?
            .iter()
            .map(OrderSummary::from)
            .collect();
        session.commit().await?;
        Ok(PurchaseHistory {
            email: buyer.email,
            orders,
        })
    }

    pub async fn order_view(&self, key: &str) -> Result<OrderView> {
        let mut session = self.session().await?;
        let order = visible_order(&mut session, key).await?;
        let published = session.settings.published_at.is_some();
        let mut display = Vec::new();
        if published {
            let seats = session.seats().await?;
            for ticket in session.tickets(order.id).await? {
                let share_url = ticket
                    .share_token
                    .as_ref()
                    .map(|token| format!("/ticket/{token}"));
                let qr_url = share_url
                    .is_none()
                    .then(|| format!("/api/order/{key}/tickets/{}/qr", ticket.position));
                display.push(view_ticket(&ticket, &seats, qr_url, share_url)?);
            }
        }
        let publish_at = session.settings.publish_at;
        session.commit().await?;
        Ok(OrderView {
            summary: OrderSummary::from(&order),
            publish_at,
            published,
            tickets: display,
        })
    }

    pub async fn order_qr(&self, key: &str, position: i16) -> Result<String> {
        let mut session = self.session().await?;
        let order = visible_order(&mut session, key).await?;
        let ticket = visible_ticket(&mut session, order.id, position).await?;
        if ticket.share_token.is_some() {
            return Err(Fault::hidden());
        }
        session.commit().await?;
        documents::qr_svg(&ticket.qr_token).map_err(Fault::internal)
    }

    pub async fn share(&self, key: &str, position: i16, input: ShareRequest) -> Result<Link> {
        if !input.confirmed {
            return Err(Fault::invalid("分配を確定してください。"));
        }
        let mut session = self.session().await?;
        let order = visible_order(&mut session, key).await?;
        let ticket = visible_ticket(&mut session, order.id, position).await?;
        if ticket.checked_at.is_some() {
            return Err(Fault::conflict("受付済みのチケットは分配できません。"));
        }
        let share = session.share_ticket(ticket.id, &token()).await?;
        session.commit().await?;
        Ok(Link {
            url: format!("/ticket/{share}"),
        })
    }

    pub async fn shared_view(&self, key: &str) -> Result<TicketView> {
        let mut session = self.session().await?;
        let ticket = shared_ticket(&mut session, key).await?;
        let seats = session.seats().await?;
        let response = view_ticket(&ticket, &seats, Some(format!("/api/ticket/{key}/qr")), None)?;
        session.commit().await?;
        Ok(response)
    }

    pub async fn shared_qr(&self, key: &str) -> Result<String> {
        let mut session = self.session().await?;
        let ticket = shared_ticket(&mut session, key).await?;
        session.commit().await?;
        documents::qr_svg(&ticket.qr_token).map_err(Fault::internal)
    }
}

fn view_ticket(
    ticket: &Ticket,
    seats: &[Seat],
    qr_url: Option<String>,
    share_url: Option<String>,
) -> Result<TicketView> {
    let seat = seats
        .iter()
        .find(|seat| seat.id == ticket.seat_id)
        .ok_or_else(|| Fault::internal("missing seat"))?;
    Ok(TicketView {
        position: ticket.position,
        seat: seat.display_name(),
        child: ticket.child,
        checked: ticket.checked_at.is_some(),
        qr_url,
        share_url,
    })
}

async fn visible_order(session: &mut Session, key: &str) -> Result<Order> {
    ensure_visible(session.now)?;
    if !is_token(key) {
        return Err(Fault::hidden());
    }
    session.public_order(key).await?.ok_or_else(Fault::hidden)
}

async fn visible_ticket(session: &mut Session, order: i64, position: i16) -> Result<Ticket> {
    if session.settings.published_at.is_none() {
        return Err(Fault::hidden());
    }
    session
        .tickets(order)
        .await?
        .into_iter()
        .find(|ticket| ticket.position == position)
        .ok_or_else(Fault::hidden)
}

async fn shared_ticket(session: &mut Session, key: &str) -> Result<Ticket> {
    ensure_visible(session.now)?;
    if session.settings.published_at.is_none() || !is_token(key) {
        return Err(Fault::hidden());
    }
    session
        .ticket_by_token(key, true)
        .await?
        .ok_or_else(Fault::hidden)
}
