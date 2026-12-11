use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use std::time::{SystemTime, UNIX_EPOCH};

pub const COOKIE: &str = "sn_session";
pub const SESSION_SECS: u64 = 30 * 24 * 3600;

pub struct Auth {
    user: String,
    password: String,
    api_token: Option<String>,
    key: Vec<u8>,
    pub secure: bool,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn eq(a: &str, b: &str) -> bool {
    // hash first so lengths don't leak
    let (ha, hb) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    ha.as_slice().ct_eq(hb.as_slice()).into()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Auth {
    pub fn new(user: String, password: String, api_token: Option<String>, secret: Option<String>, secure: bool) -> Auth {
        let seed = secret.unwrap_or_else(|| format!("sn-session:{user}:{password}"));
        let key = Sha256::digest(seed.as_bytes()).to_vec();
        Auth { user, password, api_token, key, secure }
    }

    pub fn check_login(&self, user: &str, password: &str) -> bool {
        let a = eq(user, &self.user);
        let b = eq(password, &self.password);
        a & b
    }

    fn sign(&self, msg: &str) -> String {
        let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.key).expect("hmac key");
        m.update(msg.as_bytes());
        hex(&m.finalize().into_bytes())
    }

    pub fn new_session(&self) -> String {
        let exp = (now() + SESSION_SECS).to_string();
        format!("{exp}.{}", self.sign(&exp))
    }

    pub fn verify_session(&self, v: &str) -> bool {
        let Some((exp, sig)) = v.split_once('.') else { return false };
        let ok = eq(sig, &self.sign(exp));
        ok & exp.parse::<u64>().is_ok_and(|e| e > now())
    }

    pub fn verify_token(&self, tok: &str) -> bool {
        self.api_token.as_deref().is_some_and(|t| !t.is_empty() && eq(tok, t))
    }

    pub fn has_token(&self) -> bool {
        self.api_token.as_deref().is_some_and(|t| !t.is_empty())
    }
}
