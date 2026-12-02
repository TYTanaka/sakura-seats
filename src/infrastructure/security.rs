use hmac::{Hmac, Mac};
use rand::{Rng, RngCore, rngs::OsRng};
use sha2::Sha256;

pub fn token() -> String {
    let mut bytes = [0; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn is_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn verification_code() -> String {
    format!("{:06}", OsRng.gen_range(0..1_000_000))
}

fn mac(secret: &[u8], scope: &str, value: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts any key size");
    mac.update(scope.as_bytes());
    mac.update(b"\0");
    mac.update(value.as_bytes());
    mac
}

pub fn fingerprint(secret: &[u8], scope: &str, value: &str) -> String {
    hex::encode(mac(secret, scope, value).finalize().into_bytes())
}

pub fn verify_code(secret: &[u8], scope: &str, value: &str, expected: &str) -> bool {
    hex::decode(expected)
        .is_ok_and(|expected| mac(secret, scope, value).verify_slice(&expected).is_ok())
}
