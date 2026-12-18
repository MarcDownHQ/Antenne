//! A live DASH manifest cut to a window: the segments of each `SegmentTimeline` that overlap it, as a static manifest
//! that starts where the window does.

use std::fmt::Write;

use crate::catchup::parse_date;

/// `mpd`, a dynamic manifest of one period whose sets are timed by `SegmentTimeline`, cut to `start..end` (Unix
/// seconds) and made static, long enough for the last segment of every set; `None` when it is not such a manifest or
/// keeps nothing of the window.
pub fn cut(mpd: &str, start: i64, end: i64) -> Option<String> {
    let (root_at, root_end) = tag(mpd, "<MPD")?;
    let root = &mpd[root_at..root_end];
    if attr(root, "type")? != "dynamic" || mpd.matches("<Period").count() != 1 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, reason = "milliseconds of a date in this millennium")]
    let available = (parse_date(attr(root, "availabilityStartTime")?)? * 1000.0).round() as i128;
    let (period_at, period_end) = tag(mpd, "<Period")?;
    let period = &mpd[period_at..period_end];
    let origin = available + attr(period, "start").map_or(Some(0), duration)?;
    let window = (i128::from(start) * 1000 - origin, i128::from(end) * 1000 - origin);
    let mut body = String::with_capacity(mpd.len());
    body.push_str(&mpd[root_end..period_at]);
    body.push_str(&with(period, "start", Some("PT0S")));
    let mut rest = &mpd[period_end..];
    let mut kept: Option<i128> = None;
    while let Some(at) = rest.find("<SegmentTemplate") {
        body.push_str(&rest[..at]);
        rest = &rest[at..];
        let close = rest.find("</SegmentTemplate>")?;
        let opened = rest.find('>')?;
        let (template, inner, span) = cut_template(&rest[..opened], &rest[opened..close], window)?;
        body.push_str(&template);
        body.push_str(&inner);
        kept = Some(kept.map_or(span, |k| k.max(span)));
        rest = &rest[close..];
    }
    body.push_str(rest);
    let span = kept?;
    let mut root = root.to_string();
    for name in ["availabilityStartTime", "minimumUpdatePeriod", "timeShiftBufferDepth", "suggestedPresentationDelay"] {
        root = with(&root, name, None);
    }
    root = with(&root, "type", Some("static"));
    root = with(&root, "mediaPresentationDuration", Some(&format!("PT{}.{:03}S", span / 1000, span % 1000)));
    Some(format!("{}{root}{body}", &mpd[..root_at]))
}

/// The opening tag of the first `name` element, without its `>`: where it starts and ends.
fn tag(text: &str, name: &str) -> Option<(usize, usize)> {
    let at = text.find(name)?;
    Some((at, at + text[at..].find('>')?))
}

/// A template's opening tag, offset to the window's start, and its content with only the window's segments; how many
/// milliseconds they reach past the window's start.
fn cut_template(template: &str, inner: &str, (from, to): (i128, i128)) -> Option<(String, String, i128)> {
    if template.ends_with('/') {
        return None;
    }
    let scale: i128 = attr(template, "timescale").map_or(Some(1), |s| s.parse().ok())?;
    let offset: i128 = attr(template, "presentationTimeOffset").map_or(Some(0), |s| s.parse().ok())?;
    let (first, last) = (offset + from * scale / 1000, offset + to * scale / 1000);
    let open = inner.find("<SegmentTimeline")?;
    let close = inner.find("</SegmentTimeline>")?;
    let mut clock: i128 = 0;
    let mut segments: Vec<(i128, i128)> = Vec::new();
    let entries = &inner[open + inner[open..].find('>')? + 1..close];
    for s in entries.split("<S").skip(1) {
        let s = &s[..s.find('>')?];
        clock = attr(s, "t").map_or(Some(clock), |t| t.parse().ok())?;
        let d: i128 = attr(s, "d")?.parse().ok()?;
        let r: i128 = attr(s, "r").map_or(Some(0), |r| r.parse().ok())?;
        if d <= 0 || r < 0 {
            return None;
        }
        let lo = if first > clock { (first - clock) / d } else { 0 };
        let hi = if last > clock { (r + 1).min((last - clock + d - 1) / d) } else { 0 };
        segments.extend((lo..hi).map(|k| (clock + k * d, d)));
        clock += (r + 1) * d;
    }
    let reach = segments.last().map(|(t, d)| t + d)?;
    let mut timeline = String::from("<SegmentTimeline>");
    let mut expected = None;
    for run in segments.chunk_by(|a, b| a.1 == b.1 && a.0 + a.1 == b.0) {
        let (t, d) = run[0];
        timeline.push_str("<S");
        if expected != Some(t) {
            let _ = write!(timeline, " t=\"{t}\"");
        }
        let _ = write!(timeline, " d=\"{d}\"");
        if run.len() > 1 {
            let _ = write!(timeline, " r=\"{}\"", run.len() - 1);
        }
        timeline.push_str("/>");
        expected = Some(t + d * i128::try_from(run.len()).ok()?);
    }
    let inner = format!("{}{timeline}{}", &inner[..open], &inner[close..]);
    Some((with(template, "presentationTimeOffset", Some(&first.to_string())), inner, (reach - first) * 1000 / scale))
}

/// The value of `name` in an opening tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let (at, _) = find_attr(tag, name)?;
    let value = &tag[at + name.len() + 2..];
    Some(&value[..value.find('"')?])
}

/// Where `name="…"` starts in `tag`, and where it ends.
fn find_attr(tag: &str, name: &str) -> Option<(usize, usize)> {
    let key = format!("{name}=\"");
    let mut from = 0;
    while let Some(i) = tag[from..].find(&key).map(|i| i + from) {
        if tag[..i].ends_with(char::is_whitespace) {
            let close = i + key.len() + tag[i + key.len()..].find('"')?;
            return Some((i, close + 1));
        }
        from = i + key.len();
    }
    None
}

/// `tag` with `name` set to `value`, or removed.
fn with(tag: &str, name: &str, value: Option<&str>) -> String {
    let mut out = match find_attr(tag, name) {
        Some((at, end)) => format!("{}{}", tag[..at].trim_end(), &tag[end..]),
        None => tag.to_string(),
    };
    if let Some(value) = value {
        let _ = write!(out, " {name}=\"{value}\"");
    }
    out
}

/// An ISO 8601 duration (`PT96730H31M9S`, `P1DT0.5S`) in milliseconds.
fn duration(text: &str) -> Option<i128> {
    let mut rest = text.strip_prefix('P')?;
    let mut total = 0.0;
    let mut time = false;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('T') {
            (rest, time) = (r, true);
            continue;
        }
        let unit = rest.find(|c: char| c.is_ascii_alphabetic())?;
        let n: f64 = rest[..unit].parse().ok()?;
        total += n * match (time, &rest[unit..=unit]) {
            (false, "D") => 86_400.0,
            (true, "H") => 3600.0,
            (true, "M") => 60.0,
            (true, "S") => 1.0,
            _ => return None,
        };
        rest = &rest[unit + 1..];
    }
    #[allow(clippy::cast_possible_truncation, reason = "a period's start, well within an i128")]
    Some((total * 1000.0).round() as i128)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fixture;

    /// The fixture's first segment starts at 2026-12-18T05:18:23.800Z; the first five last 1.92 s.
    const HEAD: i64 = 1_797_571_103;

    fn timelines(mpd: &str) -> Vec<&str> {
        mpd.split("<SegmentTimeline>").skip(1).map(|t| &t[..t.find("</SegmentTimeline>").unwrap()]).collect()
    }

    #[test]
    fn a_window_keeps_the_segments_overlapping_it_in_a_static_manifest() {
        let out = cut(&fixture("canalplus-dvr-cstar.mpd"), HEAD + 3, HEAD + 9).unwrap();
        assert!(out.starts_with("<?xml"));
        assert!(out.contains(r#" type="static""#) && !out.contains("dynamic"));
        for gone in ["availabilityStartTime", "minimumUpdatePeriod", "timeShiftBufferDepth"] {
            assert!(!out.contains(gone), "{gone}");
        }
        assert!(out.contains(r#"mediaPresentationDuration="PT7.400S""#));
        assert!(out.contains(r#"<Period id="period_348229869000000" start="PT0S">"#));
        assert!(out.contains(r#"presentationTimeOffset="3775007060000000""#));
        assert!(out.contains("<BaseURL>../_shared_d0e0068dcbd52196f7943a92a903ebca/</BaseURL>"));
        let [audio, video] = timelines(&out)[..] else { panic!("{out}") };
        assert_eq!(audio, r#"<S t="3775007057200000" d="19200000" r="3"/>"#);
        assert_eq!(video, audio);
        assert_eq!(out.matches("<Representation").count(), 3);
    }

    #[test]
    fn a_programme_still_on_ends_at_the_newest_segment() {
        let out = cut(&fixture("canalplus-dvr-cstar.mpd"), HEAD + 200, HEAD + 3600).unwrap();
        let [audio, _] = timelines(&out)[..] else { panic!("{out}") };
        assert!(audio.ends_with(r#"<S d="28160000"/>"#), "{audio}");
        assert!(out.contains(r#"mediaPresentationDuration="PT49.376S""#), "{out}");
    }

    #[test]
    fn a_gap_in_the_timeline_is_dated_again() {
        let mpd = r#"<MPD type="dynamic" availabilityStartTime="1970-01-01T00:00:00Z"><Period start="PT10S"><AdaptationSet><SegmentTemplate timescale="1" media="$Time$.m4s"><SegmentTimeline><S t="0" d="2" r="1"/><S t="6" d="2"/></SegmentTimeline></SegmentTemplate></AdaptationSet></Period></MPD>"#;
        let out = cut(mpd, 10, 20).unwrap();
        assert_eq!(timelines(&out), [r#"<S t="0" d="2" r="1"/><S t="6" d="2"/>"#]);
        assert!(out.contains(r#"presentationTimeOffset="0""#) && out.contains(r#"mediaPresentationDuration="PT8.000S""#));
    }

    #[test]
    fn what_cannot_be_cut_is_none() {
        let mpd = fixture("canalplus-dvr-cstar.mpd");
        assert_eq!(cut(&mpd, HEAD - 600, HEAD - 60), None);
        assert_eq!(cut(&mpd, HEAD + 4000, HEAD + 5000), None);
        assert_eq!(cut(&mpd.replace("dynamic", "static"), HEAD, HEAD + 9), None);
        assert_eq!(cut(&mpd.replace("</Period>", "</Period><Period></Period>"), HEAD, HEAD + 9), None);
        assert_eq!(cut(&mpd.replace(r#"r="4""#, r#"r="-1""#), HEAD, HEAD + 9), None);
        assert_eq!(cut(&mpd.replace(r#"d="19200000" r="4""#, r#"d="0""#), HEAD, HEAD + 9), None);
        let numbered = r#"<MPD type="dynamic" availabilityStartTime="1970-01-01T00:00:00Z"><Period><SegmentTemplate duration="2" media="$Number$.m4s"/></Period></MPD>"#;
        assert_eq!(cut(numbered, 0, 10), None);
        assert_eq!(cut("#EXTM3U", 0, 10), None);
    }

    #[test]
    fn attributes_are_read_and_written_by_their_whole_name() {
        let tag = r#"<Period id="p" start="PT1S""#;
        assert_eq!(attr(r#"<MPD availabilityStartTime="x" start="y""#, "start"), Some("y"));
        assert_eq!(attr(tag, "end"), None);
        assert_eq!(with(tag, "start", Some("PT0S")), r#"<Period id="p" start="PT0S""#);
        assert_eq!(with(tag, "id", None), r#"<Period start="PT1S""#);
        assert_eq!(with(tag, "end", None), tag);
    }

    #[test]
    fn durations_count_days_hours_minutes_and_seconds() {
        assert_eq!(duration("PT96730H31M9S"), Some(348_229_869_000));
        assert_eq!(duration("P1DT0.5S"), Some(86_400_500));
        assert_eq!(duration("PT0S"), Some(0));
        assert_eq!(duration("P1Y"), None);
        assert_eq!(duration("PTxS"), None);
        assert_eq!(duration("1H"), None);
    }
}
