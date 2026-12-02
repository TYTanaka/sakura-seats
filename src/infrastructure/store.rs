use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, Postgres, Transaction, postgres::PgPoolOptions};

use crate::domain::{Party, Seat};

const SEATS: &str = include_str!("../../data/seat-sections.csv");

#[derive(Clone)]
pub struct Store(PgPool);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "order_status", rename_all = "snake_case")]
pub enum Status {
    Held,
    Paid,
    Expired,
}

#[derive(Clone, Debug, FromRow, Serialize)]
pub struct Settings {
    pub sales_start: Option<DateTime<Utc>>,
    pub sales_end: Option<DateTime<Utc>>,
    pub publish_at: Option<DateTime<Utc>>,
    pub approved_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
pub struct Order {
    pub id: i64,
    pub buyer_id: Option<i64>,
    pub status: Status,
    pub order_token: String,
    pub zone: String,
    pub adults: i16,
    pub children: i16,
    pub special_seats: Vec<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub expires_at: DateTime<Utc>,
    pub paid_at: Option<DateTime<Utc>>,
}

impl Order {
    pub fn party(&self) -> Party {
        Party {
            adults: self.adults,
            children: self.children,
        }
    }
    pub fn number(&self) -> String {
        format!("JACK-{:05}", self.id)
    }
}

#[derive(Debug, FromRow)]
pub struct Ticket {
    pub id: i64,
    pub order_id: i64,
    pub position: i16,
    pub seat_id: String,
    pub child: bool,
    pub qr_token: String,
    pub share_token: Option<String>,
    pub checked_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
pub struct Challenge {
    pub token: String,
    pub email: String,
    pub browser_key: Option<String>,
    pub code_mac: String,
    pub expires_at: DateTime<Utc>,
    pub attempts: i16,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
pub struct Buyer {
    pub id: i64,
    pub email: String,
    pub verified_at: DateTime<Utc>,
}

#[derive(FromRow, Serialize)]
pub struct Mail {
    pub id: i64,
    pub recipient: String,
    pub subject: String,
    pub body: String,
    pub has_attachment: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct SeatRow {
    id: String,
    zone: String,
    floor: i16,
    row_no: i16,
    seat_no: i16,
    section: String,
    blocked_view: bool,
    enabled: bool,
    priority: i16,
}

impl From<SeatRow> for Seat {
    fn from(row: SeatRow) -> Self {
        Self {
            id: row.id,
            zone: row.zone,
            floor: row.floor,
            row_no: row.row_no,
            seat_no: row.seat_no,
            section: row.section,
            blocked_view: row.blocked_view,
            enabled: row.enabled,
            priority: row.priority,
        }
    }
}

#[derive(Deserialize)]
pub struct Schedule {
    pub sales_start: Option<DateTime<Utc>>,
    pub sales_end: Option<DateTime<Utc>>,
    pub publish_at: Option<DateTime<Utc>>,
}

pub struct Session {
    tx: Transaction<'static, Postgres>,
    pub settings: Settings,
    pub now: DateTime<Utc>,
}

impl Store {
    pub async fn connect(url: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let pool = PgPoolOptions::new()
            .max_connections(12)
            .connect(url)
            .await?;
        sqlx::migrate!().run(&pool).await?;
        let mut session = Self(pool.clone()).locked().await?;
        for seat in catalog()? {
            sqlx::query("INSERT INTO seats (id,zone,floor,row_no,seat_no,section,blocked_view,priority) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
                .bind(&seat.id).bind(&seat.zone).bind(seat.floor).bind(seat.row_no)
                .bind(seat.seat_no).bind(&seat.section).bind(seat.blocked_view).bind(seat.priority)
                .execute(&mut *session.tx).await?;
        }
        session.commit().await?;
        Ok(Self(pool))
    }

    pub async fn health(&self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1").execute(&self.0).await?;
        Ok(())
    }

    // All inventory and publication mutations share this lock. Calls to remote services
    // happen outside the transaction.
    pub async fn locked(&self) -> Result<Session, sqlx::Error> {
        let mut tx = self.0.begin().await?;
        let settings = sqlx::query_as("SELECT * FROM event_settings WHERE id FOR UPDATE")
            .fetch_one(&mut *tx)
            .await?;
        let now = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&mut *tx)
            .await?;
        Ok(Session { tx, settings, now })
    }
}

impl Session {
    pub async fn commit(self) -> Result<(), sqlx::Error> {
        self.tx.commit().await
    }

    pub async fn expire_holds(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE orders SET status='expired', name=NULL, email=NULL, phone=NULL, email_verified_at=NULL WHERE status='held' AND expires_at <= $1")
            .bind(self.now).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn seats(&mut self) -> Result<Vec<Seat>, sqlx::Error> {
        let rows: Vec<SeatRow> =
            sqlx::query_as("SELECT * FROM seats ORDER BY floor,row_no,section,seat_no")
                .fetch_all(&mut *self.tx)
                .await?;
        Ok(rows.into_iter().map(Seat::from).collect())
    }

    pub async fn active_orders(&mut self) -> Result<Vec<Order>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM orders WHERE status='paid' OR (status='held' AND expires_at > $1) ORDER BY paid_at NULLS LAST,id")
            .bind(self.now).fetch_all(&mut *self.tx).await
    }

    pub async fn new_hold(
        &mut self,
        hold: &str,
        public: &str,
        buyer: &Buyer,
        request_key: &str,
        zone: &str,
        party: Party,
        special: &[String],
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO orders (hold_token,order_token,zone,adults,children,special_seats,expires_at,buyer_id,hold_request_key,email,email_verified_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
            .bind(hold).bind(public).bind(zone).bind(party.adults).bind(party.children)
            .bind(special).bind(self.now + Duration::minutes(15)).bind(buyer.id)
            .bind(request_key).bind(&buyer.email).bind(buyer.verified_at).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn hold_by_request(
        &mut self,
        request_key: &str,
    ) -> Result<Option<(String, Status, i64)>, sqlx::Error> {
        sqlx::query_as("SELECT hold_token,status,buyer_id FROM orders WHERE hold_request_key=$1")
            .bind(request_key)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn held_order(&mut self, token: &str) -> Result<Option<Order>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM orders WHERE hold_token=$1")
            .bind(token)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn public_order(&mut self, token: &str) -> Result<Option<Order>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM orders WHERE order_token=$1 AND status='paid'")
            .bind(token)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn order(&mut self, number: i64) -> Result<Option<Order>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM orders WHERE id=$1 AND status='paid'")
            .bind(number)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn by_email(&mut self, email: &str) -> Result<Vec<Order>, sqlx::Error> {
        sqlx::query_as(
            "SELECT * FROM orders WHERE email=$1 AND status='paid' ORDER BY paid_at DESC,id DESC",
        )
        .bind(email)
        .fetch_all(&mut *self.tx)
        .await
    }

    pub async fn search_orders(&mut self, term: &str) -> Result<Vec<Order>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM orders WHERE status='paid' AND ($1='' OR name ILIKE '%'||$1||'%' OR email ILIKE '%'||$1||'%' OR phone ILIKE '%'||$1||'%' OR 'JACK-'||lpad(id::text,5,'0') ILIKE '%'||$1||'%') ORDER BY paid_at DESC,id DESC LIMIT 100")
            .bind(term).fetch_all(&mut *self.tx).await
    }

    pub async fn set_contact(
        &mut self,
        order: i64,
        name: &str,
        phone: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE orders SET name=$2,phone=$3 WHERE id=$1")
            .bind(order)
            .bind(name)
            .bind(phone)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn register_payment(
        &mut self,
        order: &Order,
        key: &str,
        reference: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO payments (order_id,idempotency_key,provider_reference,amount_yen) VALUES ($1,$2,$3,$4)")
            .bind(order.id).bind(key).bind(reference).bind(order.party().price()).execute(&mut *self.tx).await?;
        sqlx::query("UPDATE orders SET status='paid', paid_at=$2 WHERE id=$1")
            .bind(order.id)
            .bind(self.now)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn rate_limit(&mut self, bucket: &str, limit: i32) -> Result<bool, sqlx::Error> {
        let hits: Option<i32> = sqlx::query_scalar(
            "INSERT INTO rate_limits (bucket,started_at,hits) VALUES ($1,$2,1)
            ON CONFLICT (bucket) DO UPDATE SET
              started_at=CASE WHEN rate_limits.started_at <= $2 - interval '15 minutes' THEN $2 ELSE rate_limits.started_at END,
              hits=CASE WHEN rate_limits.started_at <= $2 - interval '15 minutes' THEN 1 ELSE rate_limits.hits+1 END
            WHERE rate_limits.started_at <= $2 - interval '15 minutes' OR rate_limits.hits < $3 RETURNING hits"
        ).bind(bucket).bind(self.now).bind(limit).fetch_optional(&mut *self.tx).await?;
        Ok(hits.is_some())
    }

    pub async fn new_challenge(
        &mut self,
        token: &str,
        email: &str,
        browser_key: &str,
        code: &str,
    ) -> Result<(), sqlx::Error> {
        self.cancel_challenge(browser_key).await?;
        sqlx::query("INSERT INTO email_challenges (token,email,browser_key,code_mac,expires_at) VALUES ($1,$2,$3,$4,$5)")
            .bind(token).bind(email).bind(browser_key).bind(code).bind(self.now + Duration::minutes(5))
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn cancel_challenge(&mut self, browser_key: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE email_challenges SET consumed_at=$2 WHERE browser_key=$1 AND consumed_at IS NULL")
            .bind(browser_key).bind(self.now).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn challenge(&mut self, token: &str) -> Result<Option<Challenge>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM email_challenges WHERE token=$1")
            .bind(token)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn challenge_attempt(
        &mut self,
        token: &str,
        accepted: bool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE email_challenges SET attempts=attempts+1,consumed_at=CASE WHEN $2 THEN $3 ELSE NULL END WHERE token=$1")
            .bind(token).bind(accepted).bind(self.now).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn start_buyer_session(
        &mut self,
        email: &str,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        let buyer_id: i64 = sqlx::query_scalar(
            "INSERT INTO buyer_accounts (email) VALUES ($1) ON CONFLICT (email) DO UPDATE SET email=EXCLUDED.email RETURNING id",
        )
        .bind(email)
        .fetch_one(&mut *self.tx)
        .await?;
        sqlx::query("DELETE FROM buyer_sessions WHERE expires_at <= $1")
            .bind(self.now)
            .execute(&mut *self.tx)
            .await?;
        sqlx::query("INSERT INTO buyer_sessions (token_hash,buyer_id,verified_at,expires_at) VALUES ($1,$2,$3,$4)")
            .bind(token_hash).bind(buyer_id).bind(self.now).bind(expires_at).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn buyer(&mut self, token_hash: &str) -> Result<Option<Buyer>, sqlx::Error> {
        sqlx::query_as("SELECT b.id,b.email,s.verified_at FROM buyer_sessions s JOIN buyer_accounts b ON b.id=s.buyer_id WHERE s.token_hash=$1 AND s.expires_at > $2")
            .bind(token_hash).bind(self.now).fetch_optional(&mut *self.tx).await
    }

    pub async fn end_buyer_session(&mut self, token_hash: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM buyer_sessions WHERE token_hash=$1")
            .bind(token_hash)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn queue_mail(
        &mut self,
        key: &str,
        to: &str,
        subject: &str,
        body: &str,
        attachment: Option<&[u8]>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO outbox (dedupe_key,recipient,subject,body,attachment) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (dedupe_key) DO NOTHING")
            .bind(key).bind(to).bind(subject).bind(body).bind(attachment).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn mail(&mut self) -> Result<Vec<Mail>, sqlx::Error> {
        sqlx::query_as("SELECT id,recipient,subject,body,attachment IS NOT NULL AS has_attachment,created_at FROM outbox ORDER BY id DESC LIMIT 100")
            .fetch_all(&mut *self.tx).await
    }

    pub async fn attachment(&mut self, id: i64) -> Result<Option<Vec<u8>>, sqlx::Error> {
        sqlx::query_scalar("SELECT attachment FROM outbox WHERE id=$1 AND attachment IS NOT NULL")
            .bind(id)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn tickets(&mut self, order: i64) -> Result<Vec<Ticket>, sqlx::Error> {
        sqlx::query_as("SELECT * FROM tickets WHERE order_id=$1 ORDER BY position")
            .bind(order)
            .fetch_all(&mut *self.tx)
            .await
    }

    pub async fn ticket_by_token(
        &mut self,
        token: &str,
        shared: bool,
    ) -> Result<Option<Ticket>, sqlx::Error> {
        let query = if shared {
            "SELECT * FROM tickets WHERE share_token=$1"
        } else {
            "SELECT * FROM tickets WHERE qr_token=$1"
        };
        sqlx::query_as(query)
            .bind(token)
            .fetch_optional(&mut *self.tx)
            .await
    }

    pub async fn create_ticket(
        &mut self,
        order: i64,
        position: i16,
        seat: &str,
        child: bool,
        qr: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO tickets (order_id,position,seat_id,child,qr_token) VALUES ($1,$2,$3,$4,$5)")
            .bind(order).bind(position).bind(seat).bind(child).bind(qr).execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn share_ticket(&mut self, ticket: i64, token: &str) -> Result<String, sqlx::Error> {
        sqlx::query_scalar("UPDATE tickets SET share_token=COALESCE(share_token,$2) WHERE id=$1 RETURNING share_token")
            .bind(ticket).bind(token).fetch_one(&mut *self.tx).await
    }

    pub async fn check_in(&mut self, ticket: i64) -> Result<bool, sqlx::Error> {
        Ok(
            sqlx::query("UPDATE tickets SET checked_at=$2 WHERE id=$1 AND checked_at IS NULL")
                .bind(ticket)
                .bind(self.now)
                .execute(&mut *self.tx)
                .await?
                .rows_affected()
                == 1,
        )
    }

    pub async fn seats_in_use(&mut self) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT seat_id FROM tickets")
            .fetch_all(&mut *self.tx)
            .await
    }

    pub async fn move_ticket(&mut self, ticket: i64, seat: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE tickets SET seat_id=$2 WHERE id=$1")
            .bind(ticket)
            .bind(seat)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn set_seat(&mut self, id: &str, enabled: bool) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE seats SET enabled=$2 WHERE id=$1")
            .bind(id)
            .bind(enabled)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn set_schedule(&mut self, schedule: Schedule) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE event_settings SET sales_start=$1,sales_end=$2,publish_at=$3,approved_at=NULL WHERE id")
            .bind(schedule.sales_start).bind(schedule.sales_end).bind(schedule.publish_at)
            .execute(&mut *self.tx).await?;
        Ok(())
    }

    pub async fn approve(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE event_settings SET approved_at=$1 WHERE id")
            .bind(self.now)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn mark_published(&mut self) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE event_settings SET published_at=$1 WHERE id")
            .bind(self.now)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub async fn audit(
        &mut self,
        actor: &str,
        action: &str,
        details: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO audit (actor,action,details) VALUES ($1,$2,$3)")
            .bind(actor)
            .bind(action)
            .bind(details)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }
}

fn catalog() -> Result<Vec<Seat>, Box<dyn std::error::Error>> {
    let mut seats = Vec::new();
    for line in SEATS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let [floor, row, section, zone, first, last, obstructed]: [&str; 7] = line
            .split(',')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "invalid seat range")?;
        let floor: i16 = floor.parse()?;
        let row_no: i16 = row.parse()?;
        for seat_no in first.parse::<i16>()?..=last.parse::<i16>()? {
            let id = match section {
                "WC" => format!("WC-{seat_no}"),
                "SL" | "SR" => format!("2F-{section}-{seat_no}"),
                _ => format!("{floor}F-{row_no:02}-{seat_no:02}"),
            };
            seats.push(Seat {
                id,
                zone: zone.to_owned(),
                floor,
                row_no,
                seat_no,
                section: section.to_owned(),
                blocked_view: obstructed
                    .split('|')
                    .any(|blocked| blocked.parse() == Ok(seat_no)),
                enabled: true,
                priority: row_no,
            });
        }
    }
    if seats.iter().filter(|seat| seat.zone != "W").count() != 451 {
        return Err("official fixed-seat catalog must have 451 seats".into());
    }
    Ok(seats)
}
