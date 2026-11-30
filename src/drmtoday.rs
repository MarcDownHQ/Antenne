//! `DRMtoday`, the Widevine license server of M6+ and RMC BFM Play: the CDM's message goes as is, with the service's
//! token in `x-dt-auth-token`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::host::{Http, Request, Response};
use crate::model::Error;

pub const LICENSE: &str = "https://lic.drmtoday.com/license-proxy-widevine/cenc/";

pub fn post(http: &impl Http, url: &str, token: &str, challenge: &[u8]) -> Result<Response, Error> {
    let post = Request::post(url, challenge.to_vec()).header("Content-Type", "application/octet-stream").header("x-dt-auth-token", token);
    http.send(&post)
}

/// The license out of `DRMtoday`'s answer: JSON with the license in base64 in `license`, or the bare license. A refusal
/// is told with the HTTP status and `DRMtoday`'s `x-dt-resp-code`, under the name of the `service`.
pub fn unwrap(service: &str, response: &Response) -> Result<Vec<u8>, Error> {
    if !response.ok() {
        let code = response.header("x-dt-resp-code").unwrap_or("none");
        return Err(Error::BadResponse(format!("{service} license refused: HTTP {}, DRMtoday code {code}", response.status)));
    }
    if !response.body.starts_with(b"{") {
        return Ok(response.body.clone());
    }
    let answer: Value = serde_json::from_slice(&response.body).unwrap_or_default();
    match (answer["status"].as_str(), answer["license"].as_str()) {
        (Some("OK"), Some(license)) => STANDARD.decode(license).map_err(|e| Error::BadResponse(format!("{service} license: {e}"))),
        (status, _) => Err(Error::BadResponse(format!("{service} license refused: {}", status.unwrap_or("no status")))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeHttp;

    fn answer(status: u16, body: &str) -> Response {
        Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() }
    }

    #[test]
    fn the_challenge_goes_as_is_with_the_token() {
        let http = FakeHttp::new().on(LICENSE, 200, "");
        post(&http, LICENSE, "up", &[8, 1, 2]).unwrap();
        let sent = &http.sent()[0];
        assert_eq!((sent.method.as_str(), sent.body.as_deref()), ("POST", Some(&[8u8, 1, 2][..])));
        let header = |name: &str| sent.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        assert_eq!(header("x-dt-auth-token"), Some("up"));
        assert_eq!(header("Content-Type"), Some("application/octet-stream"));
    }

    #[test]
    fn a_license_is_unwrapped_from_json_or_passed_as_is() {
        assert_eq!(unwrap("S", &answer(200, r#"{"status":"OK","license":"CAUSAQ==","service_version_info":{}}"#)), Ok(vec![8, 5, 18, 1]));
        assert_eq!(unwrap("S", &answer(200, "\u{8}\u{5}")), Ok(vec![8, 5]));
    }

    #[test]
    fn refusals_name_the_service() {
        assert_eq!(unwrap("S", &answer(200, r#"{"status":"ERROR"}"#)), Err(Error::BadResponse("S license refused: ERROR".into())));
        assert_eq!(unwrap("S", &answer(200, "{}")), Err(Error::BadResponse("S license refused: no status".into())));
        assert!(
            matches!(unwrap("S", &answer(200, r#"{"status":"OK","license":"!"}"#)), Err(Error::BadResponse(m)) if m.starts_with("S license:"))
        );
        let coded = Response { status: 400, headers: vec![("X-Dt-Resp-Code".into(), "10001".into())], body: Vec::new() };
        assert_eq!(unwrap("S", &coded), Err(Error::BadResponse("S license refused: HTTP 400, DRMtoday code 10001".into())));
        assert_eq!(unwrap("S", &answer(401, "")), Err(Error::BadResponse("S license refused: HTTP 401, DRMtoday code none".into())));
    }
}
