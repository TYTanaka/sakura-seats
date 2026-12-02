use chrono::Duration;
use serde::{Deserialize, Serialize};

use crate::infrastructure::{
    security::{fingerprint, is_token, token, verification_code, verify_code},
    store::{Buyer, Session},
};

use super::{
    App, Fault, Result,
    checkout::{ensure_visible, normalize_email},
};

pub const BUYER_SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
}

#[derive(Deserialize)]
pub struct LoginCode {
    pub challenge: String,
    pub code: String,
}

#[derive(Serialize)]
pub struct CodeSent {
    pub challenge: String,
    pub email: String,
    pub demo: bool,
}

fn invalid_code() -> Fault {
    Fault::invalid("確認コードが正しくないか、有効期限が切れています。")
}

impl App {
    pub async fn request_login(
        &self,
        input: LoginRequest,
        browser: &str,
        client: &str,
    ) -> Result<CodeSent> {
        let email = normalize_email(&input.email)?;
        let mut session = self.session().await?;
        ensure_visible(session.now)?;
        if !self.demo {
            return Err(Fault::unavailable("メール配信サービスを準備中です。"));
        }
        self.limit(&mut session, "otp-send-ip", client, 30).await?;
        if let Err(error) = self.limit(&mut session, "otp-send-mail", &email, 6).await {
            session.commit().await?;
            return Err(error);
        }
        let challenge = token();
        let code = verification_code();
        let code_mac = fingerprint(&self.otp_secret, &challenge, &code);
        let browser_key = fingerprint(&self.otp_secret, "login-browser", browser);
        session
            .new_challenge(&challenge, &email, &browser_key, &code_mac)
            .await?;
        session
            .queue_mail(
                &format!("otp:{challenge}"),
                &email,
                "メール確認コード",
                &format!("確認コードは {code} です。\n5分以内に入力してください。"),
                None,
            )
            .await?;
        session.commit().await?;
        Ok(CodeSent {
            challenge,
            email,
            demo: self.demo,
        })
    }

    pub async fn verify_login(
        &self,
        input: LoginCode,
        browser: Option<&str>,
        previous: Option<&str>,
        client: &str,
    ) -> Result<(String, String)> {
        let mut session = self.session().await?;
        ensure_visible(session.now)?;
        self.limit(&mut session, "otp-verify-ip", client, 45)
            .await?;
        let result = self.check_login_code(&mut session, input, browser).await;
        let email = match result {
            Ok(email) => email,
            Err(error) => {
                session.commit().await?;
                return Err(error);
            }
        };
        if let Some(previous) = previous {
            session
                .end_buyer_session(&self.buyer_token_hash(previous))
                .await?;
        }
        let token = token();
        let expires_at = session.now + Duration::seconds(BUYER_SESSION_SECONDS);
        session
            .start_buyer_session(&email, &self.buyer_token_hash(&token), expires_at)
            .await?;
        session.commit().await?;
        Ok((token, email))
    }

    async fn check_login_code(
        &self,
        session: &mut Session,
        input: LoginCode,
        browser: Option<&str>,
    ) -> Result<String> {
        let browser = browser.ok_or_else(invalid_code)?;
        if !is_token(&input.challenge) {
            return Err(invalid_code());
        }
        let challenge = session
            .challenge(&input.challenge)
            .await?
            .ok_or_else(invalid_code)?;
        let browser_key = fingerprint(&self.otp_secret, "login-browser", browser);
        if challenge.browser_key.as_deref() != Some(browser_key.as_str())
            || challenge.attempts >= 5
            || challenge.expires_at <= session.now
            || challenge.consumed_at.is_some()
        {
            return Err(invalid_code());
        }
        self.limit(session, "otp-verify-mail", &challenge.email, 15)
            .await?;
        let valid = input.code.len() == 6
            && input.code.bytes().all(|byte| byte.is_ascii_digit())
            && verify_code(
                &self.otp_secret,
                &challenge.token,
                &input.code,
                &challenge.code_mac,
            );
        session.challenge_attempt(&challenge.token, valid).await?;
        if valid {
            Ok(challenge.email)
        } else {
            Err(invalid_code())
        }
    }

    pub async fn cancel_login(&self, browser: Option<&str>) -> Result<()> {
        if let Some(browser) = browser {
            let mut session = self.session().await?;
            let browser_key = fingerprint(&self.otp_secret, "login-browser", browser);
            session.cancel_challenge(&browser_key).await?;
            session.commit().await?;
        }
        Ok(())
    }

    pub async fn logout(&self, login: Option<&str>, browser: Option<&str>) -> Result<()> {
        let mut session = self.session().await?;
        if let Some(login) = login {
            session
                .end_buyer_session(&self.buyer_token_hash(login))
                .await?;
        }
        if let Some(browser) = browser {
            let browser_key = fingerprint(&self.otp_secret, "login-browser", browser);
            session.cancel_challenge(&browser_key).await?;
        }
        session.commit().await?;
        Ok(())
    }

    pub(super) async fn require_buyer(
        &self,
        session: &mut Session,
        login: Option<&str>,
    ) -> Result<Buyer> {
        let login = login.ok_or_else(Fault::buyer_auth)?;
        session
            .buyer(&self.buyer_token_hash(login))
            .await?
            .ok_or_else(Fault::buyer_auth)
    }

    fn buyer_token_hash(&self, token: &str) -> String {
        fingerprint(&self.otp_secret, "buyer-session", token)
    }
}
