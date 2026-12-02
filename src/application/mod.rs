mod administration;
mod authentication;
mod browsing;
mod checkout;

use std::{env, sync::Arc};

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::infrastructure::{
    access::Access,
    store::{Session, Store},
};

pub use crate::infrastructure::store::Schedule;
pub use administration::{Approval, MoveSeats, SeatChange};
pub use authentication::{BUYER_SESSION_SECONDS, LoginCode, LoginRequest};
pub use browsing::ShareRequest;
pub use checkout::{Contact, HoldRequest, PaymentConsent};

#[derive(Clone)]
pub struct App {
    store: Store,
    origin: String,
    demo: bool,
    otp_secret: Arc<[u8]>,
    access: Option<Arc<Access>>,
}

#[derive(Debug, Serialize)]
pub struct Fault {
    pub code: &'static str,
    pub message: &'static str,
    #[serde(skip)]
    pub status: u16,
}

pub type Result<T> = std::result::Result<T, Fault>;

impl Fault {
    pub fn invalid(message: &'static str) -> Self {
        Self {
            code: "invalid",
            message,
            status: 400,
        }
    }
    pub fn conflict(message: &'static str) -> Self {
        Self {
            code: "conflict",
            message,
            status: 409,
        }
    }
    pub fn unauthorized() -> Self {
        Self {
            code: "auth",
            message: "スタッフ認証が必要です。",
            status: 401,
        }
    }
    pub fn buyer_auth() -> Self {
        Self {
            code: "buyer_auth",
            message: "メールアドレスでログインしてください。",
            status: 401,
        }
    }
    pub fn wrong_buyer() -> Self {
        Self {
            code: "wrong_buyer",
            message: "この購入手続きで使用したメールアドレスでログインしてください。",
            status: 403,
        }
    }
    pub fn hidden() -> Self {
        Self {
            code: "missing",
            message: "対象の情報を表示できません。",
            status: 404,
        }
    }
    pub fn expired() -> Self {
        Self {
            code: "expired",
            message: "座席の確保期限が切れました。最初からお申し込みください。",
            status: 410,
        }
    }
    pub fn throttled() -> Self {
        Self {
            code: "limit",
            message: "時間をおいてから、もう一度お試しください。",
            status: 429,
        }
    }
    pub fn unavailable(message: &'static str) -> Self {
        Self {
            code: "unavailable",
            message,
            status: 503,
        }
    }
    pub fn internal(error: impl std::fmt::Debug) -> Self {
        tracing::error!(?error, "operation failed");
        Self {
            code: "internal",
            message: "処理できませんでした。時間をおいてお試しください。",
            status: 500,
        }
    }
}

impl From<sqlx::Error> for Fault {
    fn from(value: sqlx::Error) -> Self {
        if let Some(error) = value.as_database_error() {
            return Self::internal(error.code());
        }
        Self::internal(std::mem::discriminant(&value))
    }
}

impl App {
    pub async fn from_env() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let demo = match env::var("APP_MODE")?.as_str() {
            "demo" => true,
            "access" => false,
            _ => return Err("APP_MODE must be demo or access".into()),
        };
        let public_origin = reqwest::Url::parse(&env::var("PUBLIC_ORIGIN")?)?;
        if !matches!(public_origin.scheme(), "http" | "https")
            || public_origin.path() != "/"
            || public_origin.query().is_some()
            || public_origin.fragment().is_some()
            || !public_origin.username().is_empty()
            || public_origin.password().is_some()
            || public_origin.host_str().is_none()
            || (demo && !matches!(public_origin.host_str(), Some("localhost" | "127.0.0.1")))
            || (!demo && public_origin.scheme() != "https")
        {
            return Err("invalid PUBLIC_ORIGIN".into());
        }
        let otp_secret = env::var("OTP_SECRET")?;
        if otp_secret.len() < 32 || (!demo && otp_secret.starts_with("demo-")) {
            return Err("OTP_SECRET must be at least 32 bytes and unique outside demo".into());
        }
        let access = if demo {
            None
        } else {
            Some(Arc::new(Access::from_env()?))
        };
        let store = Store::connect(&env::var("DATABASE_URL")?).await?;
        Ok(Self {
            store,
            origin: public_origin.origin().ascii_serialization(),
            demo,
            otp_secret: Arc::from(otp_secret.into_bytes()),
            access,
        })
    }

    pub fn demo(&self) -> bool {
        self.demo
    }
    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub async fn actor(&self, assertion: Option<&str>) -> Result<String> {
        if self.demo {
            return Ok("local-demo".into());
        }
        self.access
            .as_ref()
            .ok_or_else(Fault::unauthorized)?
            .authenticate(assertion.ok_or_else(Fault::unauthorized)?)
            .await
            .ok_or_else(Fault::unauthorized)
    }

    pub async fn health(&self) -> Result<()> {
        Ok(self.store.health().await?)
    }

    async fn session(&self) -> Result<Session> {
        let mut session = self.store.locked().await?;
        session.expire_holds().await?;
        Ok(session)
    }
}

const EVENT_START: &str = "2027-05-04T06:00:00Z";
const EVENT_END: &str = "2027-05-04T15:00:00Z";

fn event_time(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("valid static event date")
        .with_timezone(&Utc)
}

fn zone_name(zone: &str) -> &str {
    crate::domain::ZONES
        .iter()
        .find(|(id, _)| *id == zone)
        .map_or(zone, |(_, name)| *name)
}
