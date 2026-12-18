//! canalplus.com's live TV (CStar): the web player's own anonymous Pass token gets the free channels, as Widevine
//! DASH, with no account.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::host::{Http, Request, hex, random, random_uuid};
use crate::model::{Drm, Error, LicenseRequest, Manifest, Playback};

const PASS: &str = "https://pass-api-v2.canal-plus.com/provider/services/cpfra-fr/public/createToken";
const PASS_FORM: &str = "portailId=vbdTj7eb6aM.&media=web&vect=INTERNET&passIdType=pass&noCache=false";
const INIT: &str = "https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/3/apps/1/jobs/InitLiveTV";
const LICENSE: &str = "https://ltv.services.canalplustech.pro/api/V4/zones/cpfra/devices/31/apps/1/providers/Widevine/jobs/GetLicence";
pub const SERVICE: &str = "canalplus";

/// The live of the channel with this canalplus.com EPG id: its DASH manifest, Widevine, and in the context what
/// `license` needs.
pub fn resolve(http: &impl Http, epg: u32, now_ms: u64) -> Result<Playback, Error> {
    let pass = http.json(&Request::post(PASS, PASS_FORM.into()).header("Content-Type", "application/x-www-form-urlencoded"))?;
    let token = pass["response"]["passToken"].as_str().ok_or_else(|| bad("no anonymous Pass token"))?;
    let user = random_uuid()?;
    let device = format!("{now_ms}-{}", hex(&random::<6>()?));
    let body = json!({ "ServiceRequest": { "InData": {
        "PassData": { "Id": 0, "Token": token },
        "UserKeyId": user,
        "DeviceKeyId": device,
        "PDSData": { "GroupTypes": "1" },
        "UseRmuTokenPlaceHolder": true,
    } } });
    let init = http.json(&json_post(INIT, &body))?;
    let out = &init["ServiceResponse"]["OutData"];
    let channel = channels(out)
        .find(|c| c["EpgId"].as_str().and_then(|e| e.parse().ok()) == Some(epg))
        .ok_or_else(|| bad(&format!("no live for {epg}")))?;
    if channel["AccessRights"]["NoAccess"] != "false" {
        return Err(Error::BadResponse(format!("canalplus.com: {} needs a subscription", channel["Name"])));
    }
    let (Some(route), Some(rmu), Some(live)) = (channel["WSXUrl"].as_str(), out["RMUToken"].as_str(), out["LiveToken"].as_str()) else {
        return Err(bad(&format!("no stream for {epg}")));
    };
    let route = http.json(&Request::get(route.replace("{RMUToken}", rmu)))?;
    let url = route["primary"]["src"].as_str().filter(|u| u.starts_with("https://")).ok_or_else(|| bad("no manifest"))?;
    let context = json!({ "service": SERVICE, "epg": epg, "live": live, "user": user, "device": device }).to_string();
    let drm = Drm { manifest: Manifest::Dash, certificate: None, pssh: None, context };
    Ok(Playback { drm: Some(drm), ..Playback::direct(url) })
}

/// Sends the CDM's message to canalplus.com's license server with the playback's live token, and a fresh one if
/// that one is refused.
pub fn license(http: &impl Http, request: &LicenseRequest, now_ms: u64) -> Result<Vec<u8>, Error> {
    let context: Value = serde_json::from_str(&request.context).unwrap_or_default();
    let Some(epg) = context["epg"].as_u64().and_then(|e| u32::try_from(e).ok()) else {
        return Err(Error::BadResponse(format!("not a canalplus.com playback: {}", request.url)));
    };
    let answer = ask(http, &context, &request.challenge)?;
    let answer = if answer["ServiceResponse"]["Status"] == "0" {
        answer
    } else {
        let fresh = resolve(http, epg, now_ms)?.drm.map(|d| d.context).unwrap_or_default();
        ask(http, &serde_json::from_str(&fresh).unwrap_or_default(), &request.challenge)?
    };
    let response = &answer["ServiceResponse"];
    if response["Status"] != "0" {
        return Err(Error::BadResponse(format!("canalplus.com refused the license: {}", response["ErrorData"]["TechnicalStatus"])));
    }
    let license = response["OutData"]["LicenseInfo"].as_str().ok_or_else(|| bad("no license"))?;
    STANDARD.decode(license).map_err(|e| bad(&format!("license: {e}")))
}

fn ask(http: &impl Http, context: &Value, challenge: &[u8]) -> Result<Value, Error> {
    let body = json!({ "ServiceRequest": { "InData": {
        "EpgId": context["epg"],
        "LiveToken": context["live"],
        "UserKeyId": context["user"],
        "DeviceKeyId": context["device"],
        "ChallengeInfo": STANDARD.encode(challenge),
        "Mode": "MKPL",
        "PersistentLicense": "false",
    } } });
    http.json(&json_post(LICENSE, &body))
}

fn channels(out: &Value) -> impl Iterator<Item = &Value> {
    let groups = out["PDS"]["ChannelsGroups"]["ChannelsGroup"].as_array().map(Vec::as_slice).unwrap_or_default();
    groups.iter().filter_map(|g| g["Channels"].as_array()).flatten()
}

fn json_post(url: &str, body: &Value) -> Request {
    Request::post(url, body.to_string().into_bytes()).header("Content-Type", "application/json")
}

fn bad(what: &str) -> Error {
    Error::BadResponse(format!("canalplus.com: {what}"))
}

/// CStar's live as the fixtures resolve it.
#[cfg(test)]
pub(crate) fn fake_cstar() -> crate::testing::FakeHttp {
    tests::live(&crate::testing::fixture("canalplus-init.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LicenseKind;
    use crate::testing::{FakeHttp, fixture};

    const ROUTE: &str = "https://routemeup.canalplus-bo.net/plfiles/v2/metr/dash-ssl-event/cstar-hd.json?token=rmu-token";
    const MANIFEST: &str = "https://dsh-m015-live-aka-canalplus.akamaized.net/__token__exp=1796110000~acl=%2f*~hmac=0123/live/disk/cstar-hd/dash-fhddvr-event/cstar-hd.mpd";

    pub(super) fn live(init: &str) -> FakeHttp {
        FakeHttp::new().on(PASS, 200, &fixture("canalplus-token.json")).on(INIT, 200, init).on(
            ROUTE,
            200,
            &fixture("canalplus-route-cstar.json"),
        )
    }

    fn sent_json(http: &FakeHttp, index: usize) -> Value {
        serde_json::from_slice(http.sent()[index].body.as_deref().unwrap()).unwrap()
    }

    fn request(context: &str) -> LicenseRequest {
        LicenseRequest { kind: LicenseKind::Request, challenge: vec![8, 1], url: MANIFEST.into(), context: context.into() }
    }

    #[test]
    fn resolves_cstar_anonymously_to_widevine_dash() {
        let http = live(&fixture("canalplus-init.json"));
        let playback = resolve(&http, 513, 1_796_106_609_262).unwrap();
        assert_eq!(playback.url, MANIFEST);
        let drm = playback.drm.unwrap();
        assert_eq!((drm.manifest, drm.certificate, drm.pssh), (Manifest::Dash, None, None));
        let context: Value = serde_json::from_str(&drm.context).unwrap();
        assert_eq!((context["service"].as_str(), context["epg"].as_u64()), (Some(SERVICE), Some(513)));
        assert_eq!(context["live"], "pr0100-live-token");
        assert_eq!(http.urls(), [PASS, INIT, ROUTE]);
        assert_eq!(http.sent()[0].body.as_deref(), Some(PASS_FORM.as_bytes()));
        let init = sent_json(&http, 1);
        let data = &init["ServiceRequest"]["InData"];
        assert_eq!(data["PassData"]["Token"], "013010pass-token");
        assert_eq!(data["UserKeyId"], context["user"]);
        assert_eq!(data["DeviceKeyId"], context["device"]);
        assert!(context["device"].as_str().unwrap().starts_with("1796106609262-"));
        assert_eq!(context["device"].as_str().unwrap().len(), 26);
    }

    #[test]
    fn a_channel_the_visitor_has_no_right_to_is_an_error() {
        let init = fixture("canalplus-init.json").replace(r#""NoAccess": "false""#, r#""NoAccess": "true""#);
        let error = resolve(&live(&init), 513, 0).unwrap_err();
        assert_eq!(error, Error::BadResponse("canalplus.com: \"CSTAR\" needs a subscription".into()));
        assert_eq!(resolve(&live(&fixture("canalplus-init.json")), 9, 0), Err(bad("no live for 9")));
    }

    #[test]
    fn missing_tokens_or_streams_are_errors() {
        let no_pass = FakeHttp::new().on(PASS, 200, r#"{"response":{}}"#);
        assert_eq!(resolve(&no_pass, 513, 0), Err(bad("no anonymous Pass token")));
        let init = fixture("canalplus-init.json").replace("\"RMUToken\"", "\"Other\"");
        assert_eq!(resolve(&live(&init), 513, 0), Err(bad("no stream for 513")));
        let http = FakeHttp::new().on(PASS, 200, &fixture("canalplus-token.json")).on(INIT, 200, &fixture("canalplus-init.json")).on(
            ROUTE,
            200,
            r#"{"primary":{"src":"http://plain.test/a.mpd"}}"#,
        );
        assert_eq!(resolve(&http, 513, 0), Err(bad("no manifest")));
    }

    #[test]
    fn sends_the_challenge_with_the_live_token() {
        let http = FakeHttp::new().on(LICENSE, 200, &fixture("canalplus-license.json"));
        let context = r#"{"service":"canalplus","epg":513,"live":"pr0100-live-token","user":"u","device":"d"}"#;
        assert_eq!(license(&http, &request(context), 0).unwrap(), vec![8, 2]);
        let body = sent_json(&http, 0);
        let data = &body["ServiceRequest"]["InData"];
        assert_eq!((data["EpgId"].as_u64(), data["LiveToken"].as_str()), (Some(513), Some("pr0100-live-token")));
        assert_eq!((data["UserKeyId"].as_str(), data["DeviceKeyId"].as_str()), (Some("u"), Some("d")));
        assert_eq!((data["ChallengeInfo"].as_str(), data["Mode"].as_str()), (Some("CAE="), Some("MKPL")));
        assert_eq!(http.sent()[0].headers, vec![("Content-Type".to_string(), "application/json".to_string())]);
    }

    #[test]
    fn a_refused_license_is_asked_again_with_a_fresh_live_token() {
        let http = live(&fixture("canalplus-init.json")).on(LICENSE, 200, &fixture("canalplus-license-refused.json")).on(
            LICENSE,
            200,
            &fixture("canalplus-license.json"),
        );
        let context = r#"{"service":"canalplus","epg":513,"live":"old","user":"u","device":"d"}"#;
        assert_eq!(license(&http, &request(context), 0).unwrap(), vec![8, 2]);
        assert_eq!(http.urls(), [LICENSE, PASS, INIT, ROUTE, LICENSE]);
        assert_eq!(sent_json(&http, 4)["ServiceRequest"]["InData"]["LiveToken"], "pr0100-live-token");
    }

    #[test]
    fn a_license_refused_twice_or_unreadable_is_an_error() {
        let http = live(&fixture("canalplus-init.json")).on(LICENSE, 200, &fixture("canalplus-license-refused.json"));
        let context = r#"{"service":"canalplus","epg":513,"live":"old","user":"u","device":"d"}"#;
        let refused = "canalplus.com refused the license: \"C0041002_UNABLE_TO_EXTRACT_KEYID_FROM_CHALLENGE\"";
        assert_eq!(license(&http, &request(context), 0), Err(Error::BadResponse(refused.into())));
        let empty = FakeHttp::new().on(LICENSE, 200, r#"{"ServiceResponse":{"Status":"0","OutData":{}}}"#);
        assert_eq!(license(&empty, &request(context), 0), Err(bad("no license")));
        let garbled = FakeHttp::new().on(LICENSE, 200, r#"{"ServiceResponse":{"Status":"0","OutData":{"LicenseInfo":"!"}}}"#);
        assert!(matches!(license(&garbled, &request(context), 0), Err(Error::BadResponse(m)) if m.contains("license:")));
        assert!(matches!(license(&empty, &request("{}"), 0), Err(Error::BadResponse(m)) if m.starts_with("not a canalplus")));
    }
}
