use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use std::{
    env,
    time::{Duration, Instant},
};
use tokio::sync::RwLock;

pub struct Access {
    issuer: String,
    audience: String,
    client: reqwest::Client,
    keys: RwLock<Option<(Instant, JwkSet)>>,
}

#[derive(Deserialize)]
struct Claims {
    email: String,
}

impl Access {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let issuer = env::var("ACCESS_ISSUER")?.trim_end_matches('/').to_owned();
        let audience = env::var("ACCESS_AUDIENCE")?;
        let url = reqwest::Url::parse(&issuer)?;
        if url.scheme() != "https"
            || url.path() != "/"
            || !url
                .host_str()
                .is_some_and(|host| host.ends_with(".cloudflareaccess.com"))
            || audience.is_empty()
        {
            return Err("invalid Cloudflare Access configuration".into());
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()?;
        Ok(Self {
            issuer,
            audience,
            client,
            keys: RwLock::new(None),
        })
    }

    pub async fn authenticate(&self, token: &str) -> Option<String> {
        let header = decode_header(token).ok()?;
        if header.alg != Algorithm::RS256 {
            return None;
        }
        let kid = header.kid?;
        let cached = self.keys.read().await;
        let key = cached
            .as_ref()
            .filter(|(time, _)| time.elapsed() < Duration::from_secs(900))
            .and_then(|(_, keys)| keys.find(&kid))
            .and_then(|jwk| DecodingKey::from_jwk(jwk).ok());
        drop(cached);
        let key = match key {
            Some(key) => key,
            None => {
                let mut cache = self.keys.write().await;
                if cache.as_ref().is_none_or(|(at, keys)| {
                    at.elapsed() >= Duration::from_secs(900)
                        || (keys.find(&kid).is_none() && at.elapsed() >= Duration::from_secs(60))
                }) {
                    let response = self
                        .client
                        .get(format!("{}/cdn-cgi/access/certs", self.issuer))
                        .send()
                        .await
                        .ok()?
                        .error_for_status()
                        .ok()?;
                    *cache = Some((Instant::now(), response.json().await.ok()?));
                }
                DecodingKey::from_jwk(cache.as_ref()?.1.find(&kid)?).ok()?
            }
        };
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.audience]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);
        validation.validate_nbf = true;
        let email = decode::<Claims>(token, &key, &validation)
            .ok()?
            .claims
            .email;
        (!email.is_empty()).then_some(email)
    }
}
