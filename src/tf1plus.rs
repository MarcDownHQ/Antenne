//! TF1+ (TF1, TMC, TFX, TF1 Séries Films, LCI, Novo19): clear HLS lives that TF1's mediainfo hands out. LCI needs no
//! account; the others need a free TF1+ sign-in, which Antenne does as a TF1+ TV, by a code the viewer enters on
//! tf1.fr/tv, then keeps the long-lived token the service hands the TV, never a password.

use serde_json::{Value, json};

use crate::host::{BROWSER_UA, Http, Request, Response, Storage, encode, random_uuid};
use crate::model::{Error, Playback, Prompt};

pub const PAIRING_URL: &str = "https://www.tf1.fr/tv";
const TV: &str = "https://smart-tv-vidaa.prod.p.tf1.fr/user/token";
const MEDIAINFO: &str = "https://mediainfo.tf1.fr/mediainfocombo";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code:with_consent_ids";
const REFRESH_GRANT: &str = "smart_tv_refresh_token_with_consent_ids";
/// What the service says when it gives no polling interval or code lifetime.
const POLL: u32 = 10;
const CODE_LIFETIME: u32 = 300;
/// Taken off a token's lifetime, so a token is never sent in its last minute.
const MARGIN: u64 = 60;

pub const REFRESH: &str = "tf1:refresh";
pub const CODE: &str = "tf1:code";
pub const TOKEN: &str = "tf1:token";

/// The live with this mediainfo id; one that needs an account (all but LCI) asks the viewer to sign in.
pub fn resolve(http: &impl Http, storage: &impl Storage, live: &str) -> Result<Playback, Error> {
    let delivery = delivery(http, storage, live, "format=hls")?;
    let fallback = &delivery["fallback"];
    let url = [fallback, &delivery]
        .into_iter()
        .filter(|d| playable(d))
        .find_map(|d| d["url"].as_str().filter(|u| u.starts_with("https://")))
        .ok_or_else(|| Error::BadResponse(format!("TF1+ gave no stream for {live}")))?;
    Ok(Playback { headers: vec![("User-Agent".into(), BROWSER_UA.into())], ..Playback::direct(url) })
}

/// The account's token, renewed from the kept refresh token when it has expired. Without a sign-in, the viewer is
/// asked to enter a code, and each call until then asks the service whether they did.
pub fn session(http: &impl Http, storage: &impl Storage) -> Result<String, Error> {
    if let Some(token) = storage.get(TOKEN) {
        return Ok(token);
    }
    match storage.get(REFRESH) {
        Some(refresh) => renew(http, storage, &refresh),
        None => pair(http, storage),
    }
}

/// What mediainfo delivers for `id` in the format `query` names. It is asked for with the account's token once signed
/// in, and without one before: a refusal then asks the viewer to sign in.
pub fn delivery(http: &impl Http, storage: &impl Storage, id: &str, query: &str) -> Result<Value, Error> {
    let signed_in = storage.get(TOKEN).is_some() || storage.get(REFRESH).is_some();
    let token = if signed_in { Some(session(http, storage)?) } else { None };
    let mut delivery = lookup(http, id, query, token.as_deref())?;
    if !playable(&delivery) {
        storage.delete(TOKEN);
        delivery = lookup(http, id, query, Some(&session(http, storage)?))?;
    }
    if !playable(&delivery) {
        let reason = delivery["error"].as_str().unwrap_or("no stream");
        return Err(Error::BadResponse(format!("TF1+ refused {id}: {reason}")));
    }
    Ok(delivery)
}

fn playable(delivery: &Value) -> bool {
    delivery["code"].as_u64() == Some(200)
}

fn lookup(http: &impl Http, id: &str, query: &str, token: Option<&str>) -> Result<Value, Error> {
    let mut request = Request::get(format!("{MEDIAINFO}/{}?context=MYTF1&{query}", encode(id)));
    if let Some(token) = token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    let answer = http.json(&request)?;
    Ok(answer["delivery"].clone())
}

/// The sign-in the kept code led to, or the prompt to enter it. A code the service no longer takes is replaced.
fn pair(http: &impl Http, storage: &impl Storage) -> Result<String, Error> {
    if let Some(kept) = storage.get(CODE) {
        let kept: Value = serde_json::from_str(&kept).unwrap_or_default();
        if let (Some(device), Some(user), Some(funnel)) = (kept["device"].as_str(), kept["user"].as_str(), kept["funnel"].as_str()) {
            let body = json!({ "grant_type": DEVICE_GRANT, "device_code": device, "consent_ids": [], "funnel_id": funnel });
            let response = http.send(&post("oauth2", &body))?;
            match response.status {
                200..=299 => {
                    let answer = parse(&response, "sign-in")?;
                    let refresh =
                        answer["refresh_token"].as_str().ok_or_else(|| Error::BadResponse("TF1+ gave no refresh token".into()))?;
                    let _ = storage.set(REFRESH, refresh, None, true);
                    storage.delete(CODE);
                    return keep(storage, &answer);
                }
                403 if pending(&response) => return Err(prompt(user, kept["poll"].as_u64())),
                400 | 401 | 403 => storage.delete(CODE),
                status => return Err(Error::Http(status)),
            }
        }
    }
    let funnel = random_uuid()?;
    let response = http.send(&post("device/code", &json!({ "funnel_id": funnel })))?;
    if !response.ok() {
        return Err(Error::Http(response.status));
    }
    let answer = parse(&response, "sign-in code")?;
    let (Some(device), Some(user)) = (answer["device_code"].as_str(), answer["user_code"].as_str()) else {
        return Err(Error::BadResponse("TF1+ gave no sign-in code".into()));
    };
    let lifetime = answer["expires_in"].as_u64().and_then(|s| u32::try_from(s).ok()).unwrap_or(CODE_LIFETIME);
    let kept = json!({ "device": device, "user": user, "poll": answer["interval"], "funnel": funnel }).to_string();
    let _ = storage.set(CODE, &kept, Some(lifetime), true);
    Err(prompt(user, answer["interval"].as_u64()))
}

fn pending(response: &Response) -> bool {
    let answer: Value = serde_json::from_slice(&response.body).unwrap_or_default();
    matches!(answer["error"].as_str(), Some("authorization_pending" | "slow_down"))
}

fn prompt(user: &str, poll: Option<u64>) -> Error {
    Error::ActionRequired(Prompt {
        message: "Sign in to TF1+ with this code".into(),
        url: Some(format!("{PAIRING_URL}?user_code={}", encode(user))),
        code: Some(user.into()),
        retry_in: Some(poll.and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(POLL)),
    })
}

/// A new token from the refresh token, which the service replaces on each use. A refresh token another call has just
/// replaced is retried with the newer one; a refused one (signed out, expired) is dropped and the viewer is asked to
/// sign in again.
fn renew(http: &impl Http, storage: &impl Storage, refresh: &str) -> Result<String, Error> {
    let body = json!({ "grant_type": REFRESH_GRANT, "refresh_token": refresh, "consent_ids": [] });
    let response = http.send(&post("oauth2", &body))?;
    match response.status {
        200..=299 => {
            let answer = parse(&response, "token")?;
            if let Some(newer) = answer["refresh_token"].as_str().filter(|r| *r != refresh) {
                let _ = storage.set(REFRESH, newer, None, true);
            }
            keep(storage, &answer)
        }
        400 | 401 | 403 => {
            if let Some(newer) = storage.get(REFRESH).filter(|r| r != refresh) {
                return renew(http, storage, &newer);
            }
            for key in [REFRESH, CODE, TOKEN] {
                storage.delete(key);
            }
            pair(http, storage).and(Err(Error::AuthFailed))
        }
        status => Err(Error::Http(status)),
    }
}

/// The access token of a token answer, kept until a minute before it expires.
fn keep(storage: &impl Storage, answer: &Value) -> Result<String, Error> {
    let token = answer["access_token"].as_str().ok_or_else(|| Error::BadResponse("TF1+ gave no token".into()))?;
    let ttl = answer["expires_in"].as_u64().map_or(0, |s| s.saturating_sub(MARGIN));
    if ttl > 0 {
        let _ = storage.set(TOKEN, token, Some(u32::try_from(ttl).unwrap_or(u32::MAX)), false);
    }
    Ok(token.into())
}

fn parse(response: &Response, what: &str) -> Result<Value, Error> {
    serde_json::from_slice(&response.body).map_err(|e| Error::BadResponse(format!("TF1+ {what}: {e}")))
}

fn post(path: &str, body: &Value) -> Request {
    Request::post(format!("{TV}/{path}"), body.to_string().into_bytes())
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    pub const START: &str = "https://smart-tv-vidaa.prod.p.tf1.fr/user/token/device/code";
    pub const OAUTH: &str = "https://smart-tv-vidaa.prod.p.tf1.fr/user/token/oauth2";
    pub const TF1: &str = "https://mediainfo.tf1.fr/mediainfocombo/L_TF1?context=MYTF1&format=hls";
    pub const LCI: &str = "https://mediainfo.tf1.fr/mediainfocombo/L_LCI?context=MYTF1&format=hls";
    const TFX: &str = "https://mediainfo.tf1.fr/mediainfocombo/L_TFX?context=MYTF1&format=hls";
    const CODE_ANSWER: &str = r#"{"device_code":"dc1","user_code":"1234-5678","verification_uri":"https://www.tf1.fr/tv","verification_uri_complete":"https://www.tf1.fr/tv?user_code=1234-5678","expires_in":300,"interval":10}"#;
    const KEPT_CODE: &str = r#"{"device":"dc1","funnel":"f1","poll":10,"user":"1234-5678"}"#;
    const TOKENS: &str = r#"{"access_token":"a1","token_type":"bearer","expires_in":43200,"refresh_token":"r2","right":"SHORT"}"#;
    const PENDING: &str = r#"{"error":"authorization_pending"}"#;
    const FALLBACK: &str = "https://alive-tf1-hls.cdn-0.diff.tf1.fr/JWT/prod/TF1/cmaf/out/TF1.m3u8";

    pub fn signed_in() -> FakeStorage {
        FakeStorage::new().with(REFRESH, "r1").with(TOKEN, "t")
    }

    fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
        request.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn body(request: &Request) -> Value {
        serde_json::from_slice(request.body.as_deref().unwrap()).unwrap()
    }

    fn code_prompt(poll: u32) -> Error {
        Error::ActionRequired(Prompt {
            message: "Sign in to TF1+ with this code".into(),
            url: Some("https://www.tf1.fr/tv?user_code=1234-5678".into()),
            code: Some("1234-5678".into()),
            retry_in: Some(poll),
        })
    }

    fn clear(url: &str) -> Playback {
        Playback { headers: vec![("User-Agent".into(), BROWSER_UA.into())], ..Playback::direct(url) }
    }

    #[test]
    fn lci_plays_without_an_account() {
        let http = FakeHttp::new().on(LCI, 200, &fixture("tf1-mediainfo-lci.json"));
        let storage = FakeStorage::new();
        let playback = resolve(&http, &storage, "L_LCI").unwrap();
        assert_eq!(playback, clear("https://alive-lci-hls.cdn-0.diff.tf1.fr/JWT/prod/LCI/cmaf/out/LCI.m3u8"));
        assert_eq!(header(&http.sent()[0], "Authorization"), None);
        assert_eq!(http.urls(), [LCI]);
    }

    #[test]
    fn a_live_that_needs_an_account_shows_a_code() {
        let http = FakeHttp::new().on(TFX, 200, &fixture("tf1-mediainfo-refused.json")).on(START, 200, CODE_ANSWER);
        let storage = FakeStorage::new();
        assert_eq!(resolve(&http, &storage, "L_TFX"), Err(code_prompt(10)));
        let start = &http.sent()[1];
        assert_eq!((start.method.as_str(), start.url.as_str()), ("POST", START));
        assert_eq!(header(start, "Content-Type"), Some("application/json"));
        let funnel = body(start)["funnel_id"].as_str().unwrap().to_string();
        assert_eq!(funnel.len(), 36);
        let kept: Value = serde_json::from_str(&storage.value(CODE).unwrap().0).unwrap();
        assert_eq!(kept, json!({ "device": "dc1", "user": "1234-5678", "poll": 10, "funnel": funnel }));
        assert_eq!(storage.value(CODE).map(|(_, ttl, persist)| (ttl, persist)), Some((Some(300), true)));
    }

    #[test]
    fn a_signed_in_live_plays_its_broadcast_feed_with_a_browser_agent() {
        let http = FakeHttp::new().on(TF1, 200, &fixture("tf1-mediainfo-tf1.json"));
        assert_eq!(resolve(&http, &signed_in(), "L_TF1"), Ok(clear(FALLBACK)));
        assert_eq!(header(&http.sent()[0], "Authorization"), Some("Bearer t"));
        let only = r#"{"delivery":{"code":200,"url":"https://a.test/TMC.m3u8","fallback":{"code":403}}}"#;
        let http = FakeHttp::new().on("https://mediainfo.tf1.fr/*", 200, only);
        assert_eq!(resolve(&http, &signed_in(), "L_TMC").map(|p| p.url), Ok("https://a.test/TMC.m3u8".into()));
    }

    #[test]
    fn a_refused_token_is_renewed_once() {
        let http = FakeHttp::new()
            .on(TF1, 200, &fixture("tf1-mediainfo-refused.json"))
            .on(TF1, 200, &fixture("tf1-mediainfo-tf1.json"))
            .on(OAUTH, 200, TOKENS);
        let storage = signed_in();
        assert_eq!(resolve(&http, &storage, "L_TF1").map(|p| p.url), Ok(FALLBACK.into()));
        assert_eq!(header(&http.sent()[2], "Authorization"), Some("Bearer a1"));
        assert_eq!(storage.value(TOKEN), Some(("a1".into(), Some(43140), false)));
        let http = FakeHttp::new().on(TF1, 200, &fixture("tf1-mediainfo-refused.json")).on(OAUTH, 200, TOKENS);
        assert_eq!(resolve(&http, &signed_in(), "L_TF1"), Err(Error::BadResponse("TF1+ refused L_TF1: Permission insuffisante".into())));
    }

    #[test]
    fn a_lookup_without_a_stream_is_an_error() {
        let http = FakeHttp::new().on(TF1, 200, r#"{"delivery":{"code":200,"url":"http://a.test/x.m3u8"}}"#);
        assert_eq!(resolve(&http, &signed_in(), "L_TF1"), Err(Error::BadResponse("TF1+ gave no stream for L_TF1".into())));
        let http = FakeHttp::new().on(TF1, 200, "{}").on(OAUTH, 200, TOKENS);
        assert_eq!(resolve(&http, &signed_in(), "L_TF1"), Err(Error::BadResponse("TF1+ refused L_TF1: no stream".into())));
        let http = FakeHttp::new().on(TF1, 502, "");
        assert_eq!(resolve(&http, &signed_in(), "L_TF1"), Err(Error::Http(502)));
    }

    #[test]
    fn a_code_is_asked_about_until_it_is_entered() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        for waiting in [PENDING, r#"{"error":"slow_down"}"#] {
            let http = FakeHttp::new().on(OAUTH, 403, waiting);
            assert_eq!(session(&http, &storage), Err(code_prompt(10)));
            assert_eq!(
                body(&http.sent()[0]),
                json!({ "grant_type": DEVICE_GRANT, "device_code": "dc1", "consent_ids": [], "funnel_id": "f1" })
            );
        }
    }

    #[test]
    fn an_entered_code_keeps_the_refresh_token_and_the_access_token() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        let http = FakeHttp::new().on(OAUTH, 200, TOKENS);
        assert_eq!(session(&http, &storage), Ok("a1".into()));
        assert_eq!(storage.value(REFRESH), Some(("r2".into(), None, true)));
        assert_eq!(storage.value(TOKEN), Some(("a1".into(), Some(43140), false)));
        assert_eq!(storage.get(CODE), None);
        let http = FakeHttp::new().on(OAUTH, 200, r#"{"access_token":"a1"}"#);
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        assert_eq!(session(&http, &storage), Err(Error::BadResponse("TF1+ gave no refresh token".into())));
    }

    #[test]
    fn an_expired_or_refused_code_is_replaced() {
        for (status, answer) in [(401, r#"{"error":"expired_token"}"#), (403, r#"{"error":"access_denied"}"#), (400, "")] {
            let storage = FakeStorage::new().with(CODE, KEPT_CODE);
            let http = FakeHttp::new().on(OAUTH, status, answer).on(START, 200, r#"{"device_code":"dc2","user_code":"1234-5678"}"#);
            assert_eq!(session(&http, &storage), Err(code_prompt(10)));
            assert_eq!(http.urls(), [OAUTH, START]);
            let kept: Value = serde_json::from_str(&storage.value(CODE).unwrap().0).unwrap();
            assert_eq!((kept["device"].as_str(), storage.value(CODE).unwrap().1), (Some("dc2"), Some(300)));
        }
        let unreadable = FakeStorage::new().with(CODE, "{}");
        let http = FakeHttp::new().on(START, 200, CODE_ANSWER);
        assert_eq!(session(&http, &unreadable), Err(code_prompt(10)));
    }

    #[test]
    fn sign_in_failures_are_errors() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        assert_eq!(session(&FakeHttp::new().on(OAUTH, 500, ""), &storage), Err(Error::Http(500)));
        assert!(
            matches!(session(&FakeHttp::new().on(OAUTH, 200, "<html>"), &storage), Err(Error::BadResponse(m)) if m.starts_with("TF1+ sign-in:"))
        );
        let none = FakeStorage::new();
        assert_eq!(session(&FakeHttp::new().on(START, 503, ""), &none), Err(Error::Http(503)));
        assert_eq!(session(&FakeHttp::new().on(START, 200, "{}"), &none), Err(Error::BadResponse("TF1+ gave no sign-in code".into())));
    }

    #[test]
    fn a_kept_token_costs_no_request() {
        let http = FakeHttp::new();
        assert_eq!(session(&http, &signed_in()), Ok("t".into()));
        assert_eq!(http.urls(), Vec::<String>::new());
    }

    #[test]
    fn an_expired_token_is_renewed_and_the_newer_refresh_token_kept() {
        let storage = FakeStorage::new().with(REFRESH, "r1");
        let http = FakeHttp::new().on(OAUTH, 200, TOKENS);
        assert_eq!(session(&http, &storage), Ok("a1".into()));
        assert_eq!(body(&http.sent()[0]), json!({ "grant_type": REFRESH_GRANT, "refresh_token": "r1", "consent_ids": [] }));
        assert_eq!(storage.value(REFRESH), Some(("r2".into(), None, true)));
        let storage = FakeStorage::new().with(REFRESH, "r1");
        let http = FakeHttp::new().on(OAUTH, 200, r#"{"access_token":"a1","refresh_token":"r1"}"#);
        assert_eq!(session(&http, &storage), Ok("a1".into()));
        assert_eq!(storage.value(REFRESH), Some(("r1".into(), None, false)));
        assert_eq!(storage.get(TOKEN), None);
        let http = FakeHttp::new().on(OAUTH, 200, r#"{"refresh_token":"r3"}"#);
        assert_eq!(session(&http, &storage), Err(Error::BadResponse("TF1+ gave no token".into())));
        assert_eq!(session(&FakeHttp::new().on(OAUTH, 502, ""), &FakeStorage::new().with(REFRESH, "r1")), Err(Error::Http(502)));
    }

    #[test]
    fn a_refresh_token_replaced_meanwhile_is_retried() {
        struct Rotated(FakeStorage);
        impl Storage for Rotated {
            fn get(&self, key: &str) -> Option<String> {
                let value = self.0.get(key);
                if key == REFRESH {
                    let _ = self.0.set(REFRESH, "r9", None, true);
                }
                value
            }
            fn set(&self, key: &str, value: &str, ttl: Option<u32>, persist: bool) -> Result<(), String> {
                self.0.set(key, value, ttl, persist)
            }
            fn delete(&self, key: &str) {
                self.0.delete(key);
            }
        }
        let storage = Rotated(FakeStorage::new().with(REFRESH, "r1"));
        let http = FakeHttp::new().on(OAUTH, 401, r#"{"error":"unexpected refresh token: not found"}"#).on(OAUTH, 200, TOKENS);
        assert_eq!(session(&http, &storage), Ok("a1".into()));
        assert_eq!(body(&http.sent()[1])["refresh_token"], "r9");
    }

    #[test]
    fn a_refused_refresh_token_asks_for_a_new_code() {
        let storage = FakeStorage::new().with(REFRESH, "r1").with(CODE, KEPT_CODE);
        let http = FakeHttp::new().on(OAUTH, 401, r#"{"error":"unexpected refresh token: not found"}"#).on(START, 200, CODE_ANSWER);
        assert_eq!(session(&http, &storage), Err(code_prompt(10)));
        assert_eq!(storage.get(REFRESH), None);
        assert_eq!(http.urls(), [OAUTH, START]);
        let http = FakeHttp::new().on(OAUTH, 401, "").on(START, 200, CODE_ANSWER).on(TF1, 200, &fixture("tf1-mediainfo-refused.json"));
        assert_eq!(resolve(&http, &FakeStorage::new().with(REFRESH, "r1"), "L_TF1"), Err(code_prompt(10)));
    }
}
