//! RMC BFM Play (RMC Story, RMC Découverte, RMC Life): Antenne signs in as an RMC BFM Play TV would, by a code the
//! viewer enters on connect.rmcbfm.com, then keeps the long-lived token the service hands the TV, never a password.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use crate::drmtoday;
use crate::host::{Http, Request, Response, Storage, encode};
use crate::model::{Drm, Error, LicenseRequest, Manifest, Playback, Prompt};

pub const PAIRING_URL: &str = "https://connect.rmcbfm.com/device";
const CONNECT: &str = "https://connect.rmcbfm.com";
const PAGE: &str = "https://bff.rmcplus.fr/v1/page";
pub const CLIENT: &str = "6vkrdqltsl3uknu1d7ahra1lta";
/// The page answers HLS for the Android TV app; `web` is a 404.
pub(crate) const MODEL: &str = "androidtv-ott";
const LICENSE_HOST: &str = "https://lic.drmtoday.com/";
pub const SERVICE: &str = "rmc";
/// What the service says when it gives no polling interval or code lifetime.
const POLL: u32 = 5;
const CODE_LIFETIME: u32 = 900;
/// Taken off a token's expiry, so a token is never sent in its last minute.
const MARGIN: u64 = 60;

pub const REFRESH: &str = "rmc:refresh";
pub const CODE: &str = "rmc:code";
pub const TOKEN: &str = "rmc:token";

/// The account's token, renewed from the kept refresh token when it has expired. Without a sign-in, the viewer is
/// asked to enter a code, and each call until then asks the service whether they did.
pub fn session(http: &impl Http, storage: &impl Storage, now: u64) -> Result<String, Error> {
    if let Some(token) = storage.get(TOKEN) {
        return Ok(token);
    }
    match storage.get(REFRESH) {
        Some(refresh) => renew(http, storage, &refresh, now),
        None => pair(http, storage, now),
    }
}

/// The live of the channel with this RMC BFM Play page id: its HLS master, Widevine, and in the context what
/// `license` needs.
pub fn resolve(http: &impl Http, storage: &impl Storage, page: &str, now: u64) -> Result<Playback, Error> {
    let video = video(http, storage, page, now)?;
    if video["format"] != "hls" {
        return Err(Error::BadResponse(format!("RMC BFM Play: {page} is not HLS ({})", video["format"])));
    }
    let url = video["url"].as_str().filter(|u| u.starts_with("https://"));
    let license = video["drm"]["widevine"]["license_server_url"].as_str().filter(|u| u.starts_with(LICENSE_HOST));
    let token = video["drm"]["play_token"].as_str();
    let (Some(url), Some(license), Some(token)) = (url, license, token) else {
        return Err(Error::BadResponse(format!("RMC BFM Play: no Widevine live for {page}")));
    };
    let context = serde_json::json!({ "service": SERVICE, "channel": page, "license": license, "token": token }).to_string();
    let drm = Drm { manifest: Manifest::Hls, certificate: None, pssh: None, context };
    Ok(Playback { drm: Some(drm), ..Playback::direct(url) })
}

/// Sends the CDM's message to `DRMtoday` with the channel's play token, and a fresh one if that one is refused.
pub fn license(http: &impl Http, storage: &impl Storage, request: &LicenseRequest, now: u64) -> Result<Vec<u8>, Error> {
    let context: Value = serde_json::from_str(&request.context).unwrap_or_default();
    let fields = (context["channel"].as_str(), context["license"].as_str(), context["token"].as_str());
    let (Some(page), Some(url), Some(token)) = fields else {
        return Err(Error::BadResponse(format!("not an RMC BFM Play playback: {}", request.url)));
    };
    let mut response = drmtoday::post(http, url, token, &request.challenge)?;
    if !response.ok() {
        let fresh = resolve(http, storage, page, now)?.drm.map(|d| d.context).unwrap_or_default();
        let fresh: Value = serde_json::from_str(&fresh).unwrap_or_default();
        response = drmtoday::post(http, url, fresh["token"].as_str().unwrap_or_default(), &request.challenge)?;
    }
    drmtoday::unwrap("RMC BFM Play", &response)
}

/// The page's `video`, which it gives only to a signed-in account. Without it, the token is renewed once.
fn video(http: &impl Http, storage: &impl Storage, page: &str, now: u64) -> Result<Value, Error> {
    let ask = |token: &str| {
        let url = format!("{PAGE}?page_type=player&page_id={}&model={MODEL}", encode(page));
        let response =
            http.send(&Request::get(url).header("Authorization", &format!("Bearer {token}")).header("Accept", "application/json"))?;
        if matches!(response.status, 401 | 403) {
            return Ok(Value::Null);
        }
        if !response.ok() {
            return Err(Error::Http(response.status));
        }
        let answer: Value = serde_json::from_slice(&response.body).map_err(|e| Error::BadResponse(format!("RMC BFM Play page: {e}")))?;
        let sections = answer["sections"].as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(sections.iter().find(|s| s["video"].is_object()).map_or(Value::Null, |s| s["video"].clone()))
    };
    let video = ask(&session(http, storage, now)?)?;
    if !video.is_null() {
        return Ok(video);
    }
    storage.delete(TOKEN);
    let video = ask(&session(http, storage, now)?)?;
    if video.is_null() { Err(Error::AuthFailed) } else { Ok(video) }
}

/// The sign-in the kept code led to, or the prompt to enter it. A code the service no longer knows is replaced.
fn pair(http: &impl Http, storage: &impl Storage, now: u64) -> Result<String, Error> {
    if let Some(kept) = storage.get(CODE) {
        let kept: Value = serde_json::from_str(&kept).unwrap_or_default();
        if let (Some(device), Some(user)) = (kept["device"].as_str(), kept["user"].as_str()) {
            let body =
                form(&[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("device_code", device), ("client_id", CLIENT)]);
            let response = http.send(&post(&format!("{CONNECT}/api/device/token"), body))?;
            match response.status {
                200 => {
                    let answer = json(&response, "sign-in")?;
                    if answer["request_status"] != "ACCEPTED" {
                        return Err(prompt(user, kept["poll"].as_u64()));
                    }
                    let refresh =
                        answer["refresh_token"].as_str().ok_or_else(|| Error::BadResponse("RMC BFM Play gave no refresh token".into()))?;
                    let _ = storage.set(REFRESH, refresh, None, true);
                    storage.delete(CODE);
                    return keep(storage, &answer, now);
                }
                400 => storage.delete(CODE),
                status => return Err(Error::Http(status)),
            }
        }
    }
    let response = http.send(&post(&format!("{CONNECT}/api/device/authorize"), form(&[("client_id", CLIENT), ("scope", "openid")])))?;
    if !response.ok() {
        return Err(Error::Http(response.status));
    }
    let answer = json(&response, "sign-in code")?;
    let (Some(device), Some(user)) = (answer["device_code"].as_str(), answer["user_code"].as_str()) else {
        return Err(Error::BadResponse("RMC BFM Play gave no sign-in code".into()));
    };
    let lifetime = answer["expires_in"].as_u64().and_then(|s| u32::try_from(s).ok()).unwrap_or(CODE_LIFETIME);
    let kept = serde_json::json!({ "device": device, "user": user, "poll": answer["interval"] }).to_string();
    let _ = storage.set(CODE, &kept, Some(lifetime), true);
    Err(prompt(user, answer["interval"].as_u64()))
}

fn prompt(user: &str, poll: Option<u64>) -> Error {
    Error::ActionRequired(Prompt {
        message: "Sign in to RMC BFM Play with this code".into(),
        url: Some(format!("{PAIRING_URL}?user_code={}", encode(user))),
        code: Some(user.into()),
        retry_in: Some(poll.and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(POLL)),
    })
}

/// A new token from the refresh token. A refused refresh token (signed out, expired) is dropped and the viewer is asked
/// to sign in again.
fn renew(http: &impl Http, storage: &impl Storage, refresh: &str, now: u64) -> Result<String, Error> {
    let body = form(&[("grant_type", "refresh_token"), ("client_id", CLIENT), ("refresh_token", refresh)]);
    let response = http.send(&post(&format!("{CONNECT}/oauth2/token"), body))?;
    match response.status {
        200..=299 => {
            let answer = json(&response, "token")?;
            if let Some(newer) = answer["refresh_token"].as_str().filter(|r| *r != refresh) {
                let _ = storage.set(REFRESH, newer, None, true);
            }
            keep(storage, &answer, now)
        }
        400 | 401 => {
            for key in [REFRESH, CODE, TOKEN] {
                storage.delete(key);
            }
            pair(http, storage, now).and(Err(Error::AuthFailed))
        }
        status => Err(Error::Http(status)),
    }
}

/// The access token of a token answer, kept until a minute before it expires.
fn keep(storage: &impl Storage, answer: &Value, now: u64) -> Result<String, Error> {
    let token = answer["access_token"].as_str().ok_or_else(|| Error::BadResponse("RMC BFM Play gave no token".into()))?;
    let ttl = expiry(token).map_or(0, |exp| exp.saturating_sub(now + MARGIN));
    if ttl > 0 {
        let _ = storage.set(TOKEN, token, Some(u32::try_from(ttl).unwrap_or(u32::MAX)), false);
    }
    Ok(token.into())
}

fn expiry(jwt: &str) -> Option<u64> {
    let payload = URL_SAFE_NO_PAD.decode(jwt.split('.').nth(1)?.trim_end_matches('=')).ok()?;
    serde_json::from_slice::<Value>(&payload).ok()?["exp"].as_u64()
}

fn json(response: &Response, what: &str) -> Result<Value, Error> {
    serde_json::from_slice(&response.body).map_err(|e| Error::BadResponse(format!("RMC BFM Play {what}: {e}")))
}

fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    fields.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&").into_bytes()
}

fn post(url: &str, body: Vec<u8>) -> Request {
    Request::post(url, body).header("Content-Type", "application/x-www-form-urlencoded")
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::testing::{FakeHttp, FakeStorage, fixture};

    pub const NOW: u64 = 1_796_020_000;
    pub const AUTHORIZE: &str = "https://connect.rmcbfm.com/api/device/authorize";
    pub const POLLED: &str = "https://connect.rmcbfm.com/api/device/token";
    pub const RENEW: &str = "https://connect.rmcbfm.com/oauth2/token";
    pub const PAGE_STORY: &str = "https://bff.rmcplus.fr/v1/page?page_type=player&page_id=rmc_story&model=androidtv-ott";
    pub const LICENSE: &str = "https://lic.drmtoday.com/license-proxy-widevine/cenc/?specConform=true";
    /// A token whose payload is `{"exp": NOW + 3600}`.
    pub const ACCESS: &str = "h.eyJleHAiOjE3OTYwMjM2MDB9.s";
    const CODE_ANSWER: &str = r#"{"device_code":"dc1","user_code":"ABC-123","verification_uri":"https://connect.rmcbfm.com/device","expires_in":900,"interval":5}"#;
    const KEPT_CODE: &str = r#"{"device":"dc1","poll":5,"user":"ABC-123"}"#;

    fn accepted() -> String {
        format!(r#"{{"deviceCode":"dc1","request_status":"ACCEPTED","access_token":"{ACCESS}","id_token":"i","refresh_token":"r1"}}"#)
    }

    pub fn signed_in() -> FakeStorage {
        FakeStorage::new().with(REFRESH, "r1").with(TOKEN, "t")
    }

    fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
        request.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn body(request: &Request) -> String {
        String::from_utf8(request.body.clone().unwrap()).unwrap()
    }

    fn code_prompt(poll: u32) -> Error {
        Error::ActionRequired(Prompt {
            message: "Sign in to RMC BFM Play with this code".into(),
            url: Some("https://connect.rmcbfm.com/device?user_code=ABC-123".into()),
            code: Some("ABC-123".into()),
            retry_in: Some(poll),
        })
    }

    #[test]
    fn a_first_play_shows_a_code() {
        let http = FakeHttp::new().on(AUTHORIZE, 200, CODE_ANSWER);
        let storage = FakeStorage::new();
        assert_eq!(session(&http, &storage, NOW), Err(code_prompt(5)));
        assert_eq!(storage.value(CODE), Some((KEPT_CODE.into(), Some(900), true)));
        let start = &http.sent()[0];
        assert_eq!(start.method, "POST");
        assert_eq!(body(start), "client_id=6vkrdqltsl3uknu1d7ahra1lta&scope=openid");
        assert_eq!(header(start, "Content-Type"), Some("application/x-www-form-urlencoded"));
    }

    #[test]
    fn a_code_is_asked_about_until_it_is_entered() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        for waiting in [r#"{"STATUS":"PENDING"}"#, r#"{"STATUS":"SLOW_DOWN"}"#] {
            let http = FakeHttp::new().on(POLLED, 200, waiting);
            assert_eq!(session(&http, &storage, NOW), Err(code_prompt(5)));
            assert_eq!(
                body(&http.sent()[0]),
                "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&device_code=dc1&client_id=6vkrdqltsl3uknu1d7ahra1lta"
            );
        }
    }

    #[test]
    fn an_entered_code_keeps_the_refresh_token_and_the_access_token() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        let http = FakeHttp::new().on(POLLED, 200, &accepted());
        assert_eq!(session(&http, &storage, NOW), Ok(ACCESS.into()));
        assert_eq!(storage.value(REFRESH), Some(("r1".into(), None, true)));
        assert_eq!(storage.value(TOKEN), Some((ACCESS.into(), Some(3540), false)));
        assert_eq!(storage.get(CODE), None);
    }

    #[test]
    fn a_forgotten_code_is_replaced() {
        let storage = FakeStorage::new().with(CODE, KEPT_CODE);
        let http = FakeHttp::new().on(POLLED, 400, r#"{"errorCode":"NO_AUTH_REQUEST_FOUND"}"#).on(
            AUTHORIZE,
            200,
            r#"{"device_code":"dc2","user_code":"ABC-123"}"#,
        );
        assert_eq!(session(&http, &storage, NOW), Err(code_prompt(5)));
        assert_eq!(storage.value(CODE), Some((r#"{"device":"dc2","poll":null,"user":"ABC-123"}"#.into(), Some(900), true)));
        let unreadable = FakeStorage::new().with(CODE, "{}");
        assert_eq!(session(&http, &unreadable, NOW), Err(code_prompt(5)));
        assert_eq!(http.urls().last().map(String::as_str), Some(AUTHORIZE));
    }

    #[test]
    fn a_kept_token_costs_no_request() {
        let http = FakeHttp::new();
        assert_eq!(session(&http, &signed_in(), NOW), Ok("t".into()));
        assert_eq!(http.urls(), Vec::<String>::new());
    }

    #[test]
    fn an_expired_token_is_renewed_from_the_refresh_token() {
        let storage = FakeStorage::new().with(REFRESH, "r1");
        let http = FakeHttp::new().on(RENEW, 200, &format!(r#"{{"access_token":"{ACCESS}","refresh_token":"r1","expires_in":3600}}"#));
        assert_eq!(session(&http, &storage, NOW), Ok(ACCESS.into()));
        assert_eq!(body(&http.sent()[0]), "grant_type=refresh_token&client_id=6vkrdqltsl3uknu1d7ahra1lta&refresh_token=r1");
        assert_eq!(storage.value(REFRESH), Some(("r1".into(), None, false)));
        let storage = FakeStorage::new().with(REFRESH, "r1");
        let http = FakeHttp::new().on(RENEW, 200, r#"{"access_token":"opaque","refresh_token":"r2"}"#);
        assert_eq!(session(&http, &storage, NOW), Ok("opaque".into()));
        assert_eq!(storage.value(REFRESH), Some(("r2".into(), None, true)));
        assert_eq!(storage.get(TOKEN), None);
    }

    #[test]
    fn a_refused_refresh_token_asks_for_a_new_code() {
        let storage = FakeStorage::new().with(REFRESH, "r1").with(CODE, KEPT_CODE);
        let http = FakeHttp::new().on(RENEW, 401, r#"{"errorCode":"EXPIRED_REFRESH_TOKEN"}"#).on(AUTHORIZE, 200, CODE_ANSWER);
        assert_eq!(session(&http, &storage, NOW), Err(code_prompt(5)));
        assert_eq!(storage.get(REFRESH), None);
        assert_eq!(http.urls(), [RENEW, AUTHORIZE]);
    }

    #[test]
    fn service_failures_are_errors() {
        let fresh = FakeStorage::new();
        assert_eq!(session(&FakeHttp::new().on(AUTHORIZE, 400, "{}"), &fresh, NOW), Err(Error::Http(400)));
        assert!(
            matches!(session(&FakeHttp::new().on(AUTHORIZE, 200, "{}"), &fresh, NOW), Err(Error::BadResponse(m)) if m.contains("code"))
        );
        assert!(matches!(session(&FakeHttp::new().on(AUTHORIZE, 200, "<html>"), &fresh, NOW), Err(Error::BadResponse(_))));
        let waiting = FakeStorage::new().with(CODE, KEPT_CODE);
        assert_eq!(session(&FakeHttp::new().on(POLLED, 500, ""), &waiting, NOW), Err(Error::Http(500)));
        let no_refresh = r#"{"request_status":"ACCEPTED","access_token":"a"}"#;
        assert!(
            matches!(session(&FakeHttp::new().on(POLLED, 200, no_refresh), &waiting, NOW), Err(Error::BadResponse(m)) if m.contains("refresh"))
        );
        let renewing = FakeStorage::new().with(REFRESH, "r1");
        assert_eq!(session(&FakeHttp::new().on(RENEW, 503, ""), &renewing, NOW), Err(Error::Http(503)));
        assert!(
            matches!(session(&FakeHttp::new().on(RENEW, 200, "{}"), &renewing, NOW), Err(Error::BadResponse(m)) if m.contains("no token"))
        );
        assert_eq!(expiry("a.!!.c"), None);
    }

    fn context(token: &str) -> String {
        serde_json::json!({ "service": "rmc", "channel": "rmc_story", "license": LICENSE, "token": token }).to_string()
    }

    fn challenge(context: &str) -> LicenseRequest {
        LicenseRequest {
            kind: crate::model::LicenseKind::Request,
            challenge: vec![8, 1, 2],
            url: "https://live.test/master.m3u8".into(),
            context: context.into(),
        }
    }

    #[test]
    fn a_live_is_its_hls_master_with_the_play_token() {
        let http = FakeHttp::new().on(PAGE_STORY, 200, &fixture("rmc-page-rmc-story.json"));
        let playback = resolve(&http, &signed_in(), "rmc_story", NOW).unwrap();
        assert_eq!(playback.url, "https://live-cdn-rmcstor-rmcbfm-fr-euw1.rmc.bct.nextradiotv.com/master.m3u8");
        assert_eq!((playback.headers.len(), playback.relay), (0, None));
        let drm = playback.drm.unwrap();
        assert_eq!((drm.manifest, drm.certificate, drm.pssh), (Manifest::Hls, None, None));
        assert_eq!(
            serde_json::from_str::<Value>(&drm.context).unwrap(),
            serde_json::from_str::<Value>(&context("play.token.story")).unwrap()
        );
        assert_eq!(header(&http.sent()[0], "Authorization"), Some("Bearer t"));
    }

    #[test]
    fn a_page_without_a_video_renews_the_token_once() {
        let storage = signed_in();
        let http = FakeHttp::new()
            .on(PAGE_STORY, 200, r#"{"sections":[{"authent":true}]}"#)
            .on(PAGE_STORY, 200, &fixture("rmc-page-rmc-story.json"))
            .on(RENEW, 200, &format!(r#"{{"access_token":"{ACCESS}"}}"#));
        assert!(resolve(&http, &storage, "rmc_story", NOW).is_ok());
        assert_eq!(http.urls(), [PAGE_STORY, RENEW, PAGE_STORY]);
        assert_eq!(header(&http.sent()[2], "Authorization"), Some(format!("Bearer {ACCESS}").as_str()));
        let http = FakeHttp::new().on(PAGE_STORY, 401, "").on(RENEW, 200, r#"{"access_token":"a"}"#);
        assert_eq!(resolve(&http, &signed_in(), "rmc_story", NOW), Err(Error::AuthFailed));
    }

    #[test]
    fn a_live_needs_the_sign_in_first() {
        let http = FakeHttp::new().on(AUTHORIZE, 200, CODE_ANSWER);
        assert_eq!(resolve(&http, &FakeStorage::new(), "rmc_story", NOW), Err(code_prompt(5)));
        assert_eq!(http.urls(), [AUTHORIZE]);
    }

    #[test]
    fn a_live_that_is_not_widevine_hls_is_an_error() {
        let page = fixture("rmc-page-rmc-story.json");
        let bad = |from: &str, to: &str| {
            let http = FakeHttp::new().on(PAGE_STORY, 200, &page.replace(from, to));
            resolve(&http, &signed_in(), "rmc_story", NOW)
        };
        assert!(matches!(bad(r#""format": "hls""#, r#""format": "dash""#), Err(Error::BadResponse(m)) if m.contains("not HLS")));
        assert!(
            matches!(bad("https://lic.drmtoday.com/license-proxy-widevine", "https://evil.test/w"), Err(Error::BadResponse(m)) if m.contains("no Widevine"))
        );
        assert!(matches!(bad(r#""play_token""#, r#""no_token""#), Err(Error::BadResponse(m)) if m.contains("no Widevine")));
        let http = FakeHttp::new().on(PAGE_STORY, 500, "");
        assert_eq!(resolve(&http, &signed_in(), "rmc_story", NOW), Err(Error::Http(500)));
        let http = FakeHttp::new().on(PAGE_STORY, 200, "<html>");
        assert!(matches!(resolve(&http, &signed_in(), "rmc_story", NOW), Err(Error::BadResponse(m)) if m.contains("page")));
    }

    #[test]
    fn a_license_goes_to_the_page_s_server_with_the_play_token() {
        let http = FakeHttp::new().on(LICENSE, 200, "\u{8}\u{5}");
        assert_eq!(license(&http, &FakeStorage::new(), &challenge(&context("p1")), NOW), Ok(vec![8, 5]));
        let post = &http.sent()[0];
        assert_eq!((post.url.as_str(), post.body.as_deref()), (LICENSE, Some(&[8u8, 1, 2][..])));
        assert_eq!(header(post, "x-dt-auth-token"), Some("p1"));
    }

    #[test]
    fn a_refused_play_token_is_replaced_once() {
        let refused = Response { status: 403, headers: vec![("x-dt-resp-code".into(), "41".into())], body: Vec::new() };
        let http = FakeHttp::new().answer(LICENSE, Ok(refused.clone())).on(LICENSE, 200, "\u{8}\u{5}").on(
            PAGE_STORY,
            200,
            &fixture("rmc-page-rmc-story.json"),
        );
        assert_eq!(license(&http, &signed_in(), &challenge(&context("old")), NOW), Ok(vec![8, 5]));
        assert_eq!(header(&http.sent()[2], "x-dt-auth-token"), Some("play.token.story"));
        let http = FakeHttp::new().answer(LICENSE, Ok(refused)).on(PAGE_STORY, 200, &fixture("rmc-page-rmc-story.json"));
        let refused = license(&http, &signed_in(), &challenge(&context("old")), NOW);
        assert_eq!(refused, Err(Error::BadResponse("RMC BFM Play license refused: HTTP 403, DRMtoday code 41".into())));
    }

    #[test]
    fn a_license_needs_an_rmc_context() {
        let refused = license(&FakeHttp::new(), &FakeStorage::new(), &challenge(r#"{"channel":"M6","token":"t"}"#), NOW);
        assert!(matches!(refused, Err(Error::BadResponse(m)) if m.contains("not an RMC BFM Play")));
    }
}
