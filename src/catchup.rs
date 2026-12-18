//! Catch-up on a live that keeps its last hours, which `filter` cuts to the programme asked for.
//! The master is marked with the window; `filter` passes the mark on to every playlist the master names, then cuts
//! each one to the segments of the window, closed like a VOD once the programme has ended. A DASH manifest is cut
//! by [`crate::mpd::cut`].

const FRANCE_TV: u32 = 4 * 3600;

/// The lives that keep their last hours with one clock and no splice, and how far back they reach: France TV's as
/// observed on 2026-12-05, canalplus.com's CStar on 2026-12-18.
pub const CHANNELS: &[(&str, u32)] = &[
    ("france-2", FRANCE_TV),
    ("france-3", FRANCE_TV),
    ("france-4", FRANCE_TV),
    ("france-5", FRANCE_TV),
    ("franceinfo", FRANCE_TV),
    ("lcp", FRANCE_TV),
    ("arte", FRANCE_TV),
    ("tv5monde", FRANCE_TV),
    ("mieux", FRANCE_TV),
    ("france-24", FRANCE_TV),
    ("cstar", 8 * 3600),
];

/// How far back `channel`'s catch-up reaches, in seconds; none for a channel without one.
pub fn window_of(channel: &str) -> Option<u32> {
    CHANNELS.iter().find(|(id, _)| *id == channel).map(|(_, seconds)| *seconds)
}

use std::fmt::Write;

const MARK: &str = "antenne_window=";

/// `url` carrying the window `start..end` (Unix seconds), which the service ignores and `filter` reads back.
pub fn mark(url: &str, start: i64, end: i64) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}{MARK}{start}-{end}")
}

pub fn window(url: &str) -> Option<(i64, i64)> {
    let query = url.split_once('?')?.1;
    let value = query.split('&').find_map(|p| p.strip_prefix(MARK))?;
    let (start, end) = value.split_once('-')?;
    Some((start.parse().ok()?, end.parse().ok()?))
}

/// A playlist or DASH manifest of a marked catch-up, cut to its window; anything else as it came.
pub fn filter(url: &str, body: &str, now: i64) -> Option<String> {
    let (start, end) = window(url)?;
    if body.trim_start().starts_with('<') {
        return crate::mpd::cut(body, start, end);
    }
    if !body.starts_with("#EXTM3U") {
        return None;
    }
    if body.contains("#EXT-X-STREAM-INF") { Some(mark_children(body, url, start, end)) } else { cut(body, start, end, now) }
}

/// The master with every playlist it names made absolute and marked, since the relay resolves them against an
/// address whose query it drops.
fn mark_children(master: &str, url: &str, start: i64, end: i64) -> String {
    let base = url.split_once('?').map_or(url, |(path, _)| path);
    let marked = |uri: &str| mark(&absolute(base, uri), start, end);
    let mut out = String::with_capacity(master.len() * 2);
    for line in master.lines().filter(|l| !l.is_empty()) {
        if !line.starts_with('#') {
            out.push_str(&marked(line));
        } else if let Some((head, rest)) = line.split_once("URI=\"")
            && let Some((uri, tail)) = rest.split_once('"')
        {
            out.push_str(head);
            out.push_str("URI=\"");
            out.push_str(&marked(uri));
            out.push('"');
            out.push_str(tail);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn absolute(base: &str, uri: &str) -> String {
    if uri.starts_with("https://") || uri.starts_with("http://") {
        uri.to_string()
    } else if let Some(path) = uri.strip_prefix('/') {
        let origin_end = base.find("://").map_or(0, |i| i + 3);
        let origin = base[origin_end..].find('/').map_or(base, |i| &base[..origin_end + i]);
        format!("{origin}/{path}")
    } else {
        format!("{}/{uri}", base.rsplit_once('/').map_or(base, |(dir, _)| dir))
    }
}

struct Segment<'a> {
    tags: Vec<&'a str>,
    uri: &'a str,
    start: f64,
    duration: f64,
}

/// The segments of a media playlist that overlap `start..end`, renumbered and dated from the first kept; `None`
/// when the playlist has no `PROGRAM-DATE-TIME` to place them.
fn cut(playlist: &str, start: i64, end: i64, now: i64) -> Option<String> {
    let mut header: Vec<&str> = Vec::new();
    let mut pending: Vec<&str> = Vec::new();
    let mut segments: Vec<Segment> = Vec::new();
    let mut sequence: i64 = 0;
    let mut clock: Option<f64> = None;
    let mut duration = 0.0;
    for line in playlist.lines().filter(|l| !l.is_empty()) {
        if let Some(date) = line.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
            clock = Some(parse_date(date)?);
        } else if let Some(n) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            sequence = n.trim().parse().ok()?;
        } else if line.starts_with("#EXT-X-ENDLIST") || line.starts_with("#EXT-X-PLAYLIST-TYPE") {
        } else if let Some(info) = line.strip_prefix("#EXTINF:") {
            duration = info.split(',').next()?.trim().parse().ok()?;
            pending.push(line);
        } else if line.starts_with('#') {
            if segments.is_empty() && pending.is_empty() { header.push(line) } else { pending.push(line) }
        } else {
            let at = clock?;
            segments.push(Segment { tags: std::mem::take(&mut pending), uri: line, start: at, duration });
            clock = Some(at + duration);
        }
    }
    #[allow(clippy::cast_precision_loss, reason = "Unix seconds fit in an f64's mantissa")]
    let (from, to) = (start as f64, end as f64);
    let first = segments.iter().position(|s| s.start + s.duration > from)?;
    let kept: Vec<&Segment> = segments[first..].iter().take_while(|s| s.start < to).collect();
    let ended = end <= now && segments.last().is_some_and(|s| s.start + s.duration >= to);
    let mut out = String::with_capacity(playlist.len());
    for line in &header {
        out.push_str(line);
        out.push('\n');
    }
    if ended {
        out.push_str("#EXT-X-PLAYLIST-TYPE:VOD\n");
    } else {
        out.push_str("#EXT-X-START:TIME-OFFSET=0,PRECISE=YES\n");
    }
    let _ = writeln!(out, "#EXT-X-MEDIA-SEQUENCE:{}", sequence + i64::try_from(first).ok()?);
    if let Some(s) = kept.first() {
        let _ = writeln!(out, "#EXT-X-PROGRAM-DATE-TIME:{}", format_date(s.start));
    }
    for s in kept {
        for tag in &s.tags {
            out.push_str(tag);
            out.push('\n');
        }
        out.push_str(s.uri);
        out.push('\n');
    }
    if ended {
        out.push_str("#EXT-X-ENDLIST\n");
    }
    Some(out)
}

/// `2026-12-03T15:25:35.280Z` (UTC, or with a `+hh:mm` offset) in Unix seconds.
pub(crate) fn parse_date(date: &str) -> Option<f64> {
    let date = date.trim();
    let (day, time) = date.split_once('T')?;
    let mut ymd = day.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (ymd.next()?.ok()?, ymd.next()?.ok()?, ymd.next()?.ok()?);
    let (clock, offset) = match time.find(['Z', '+', '-']) {
        Some(i) => (&time[..i], &time[i..]),
        None => (time, "Z"),
    };
    let mut hms = clock.splitn(3, ':');
    let (hours, minutes) = (hms.next()?.parse::<i64>().ok()?, hms.next()?.parse::<i64>().ok()?);
    let seconds: f64 = hms.next()?.parse().ok()?;
    let offset = match offset.as_bytes().first() {
        Some(b'+' | b'-') => {
            let sign = if offset.starts_with('-') { -1 } else { 1 };
            let (oh, om) = offset[1..].split_once(':').unwrap_or((&offset[1..3.min(offset.len())], "0"));
            sign * (oh.parse::<i64>().ok()? * 3600 + om.parse::<i64>().ok()? * 60)
        }
        _ => 0,
    };
    #[allow(clippy::cast_precision_loss, reason = "Unix seconds fit in an f64's mantissa")]
    Some((days_from_civil(year, month, day) * 86_400 + hours * 3600 + minutes * 60 - offset) as f64 + seconds)
}

#[allow(clippy::cast_possible_truncation, reason = "milliseconds of a date in this millennium")]
fn format_date(seconds: f64) -> String {
    let millis = (seconds * 1000.0).round() as i64;
    let (days, rest) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    let (year, month, day) = civil_from_days(days);
    let (hours, minutes, secs, ms) = (rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60, rest % 1000);
    format!("{year:04}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{secs:02}.{ms:03}Z")
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fixture;

    const MASTER: &str = "https://simulcast-b.ftven.fr/TOKEN/simulcast/France_2/hls_fr2/index.m3u8?hdnea=exp=1~acl=%2f*~hmac=0";
    const VARIANT: &str = "https://simulcast-b.ftven.fr/TOKEN/simulcast/France_2/hls_fr2/France_2-avc1_400000=8.m3u8";
    /// The variant fixture's first segment starts at 2026-12-03T15:25:35.280Z; each lasts 7.68 s.
    const HEAD: i64 = 1_796_311_535;

    #[test]
    fn the_window_travels_in_the_query() {
        assert_eq!(mark("https://a.test/m.m3u8", 10, 20), "https://a.test/m.m3u8?antenne_window=10-20");
        let marked = mark(MASTER, 10, 20);
        assert!(marked.starts_with(MASTER) && marked.ends_with("&antenne_window=10-20"));
        assert_eq!(window(&marked), Some((10, 20)));
        assert_eq!(window(MASTER), None);
        assert_eq!(window("https://a.test/m.m3u8?antenne_window=x-2"), None);
    }

    #[test]
    fn the_master_marks_every_playlist_it_names() {
        let master = fixture("ftv-live-master-france-2.m3u8");
        let out = filter(&mark(MASTER, 10, 20), &master, 30).unwrap();
        let base = "https://simulcast-b.ftven.fr/TOKEN/simulcast/France_2/hls_fr2/";
        assert!(out.contains(&format!("\n{base}France_2-avc1_118000=9.m3u8?antenne_window=10-20\n")));
        assert!(out.contains(&format!("URI=\"{base}France_2-mp4a_96000_fra=1.m3u8?antenne_window=10-20\"")));
        assert!(out.contains(&format!("URI=\"{base}France_2-dfxp_10000_fra_CAPT=11.m3u8?antenne_window=10-20\"")));
        assert_eq!(out.lines().filter(|l| l.contains("antenne_window")).count(), 10);
        assert!(out.contains("#EXT-X-INDEPENDENT-SEGMENTS"));
    }

    #[test]
    fn an_ended_programme_is_cut_and_closed() {
        let variant = fixture("ftv-live-variant-france-2.m3u8");
        let out = filter(&mark(VARIANT, HEAD + 8, HEAD + 20), &variant, HEAD + 3600).unwrap();
        assert!(out.contains("#EXT-X-PLAYLIST-TYPE:VOD\n"));
        assert!(out.contains("#EXT-X-MEDIA-SEQUENCE:48989733\n"));
        assert!(out.contains("#EXT-X-PROGRAM-DATE-TIME:2026-12-03T15:25:42.960Z\n"));
        assert!(out.contains("#EXT-X-KEY:METHOD=AES-128"));
        let segments: Vec<&str> = out.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(segments.len(), 2);
        assert!(segments[0].ends_with("seq=48989733.ts") && segments[1].ends_with("seq=48989734.ts"));
        assert!(out.ends_with("#EXT-X-ENDLIST\n"));
    }

    #[test]
    fn a_programme_still_on_starts_at_its_beginning_and_stays_open() {
        let variant = fixture("ftv-live-variant-france-2.m3u8");
        let out = filter(&mark(VARIANT, HEAD + 30, HEAD + 3600), &variant, HEAD + 60).unwrap();
        assert!(out.contains("#EXT-X-START:TIME-OFFSET=0,PRECISE=YES\n"));
        assert!(out.contains("#EXT-X-MEDIA-SEQUENCE:48989735\n"));
        assert_eq!(out.lines().filter(|l| !l.starts_with('#')).count(), 5);
        assert!(!out.contains("#EXT-X-ENDLIST"));
    }

    #[test]
    fn an_ended_programme_stays_open_until_its_end_is_published() {
        let variant = fixture("ftv-live-variant-france-2.m3u8");
        let out = filter(&mark(VARIANT, HEAD + 30, HEAD + 100), &variant, HEAD + 200).unwrap();
        assert!(!out.contains("#EXT-X-PLAYLIST-TYPE:VOD"));
        assert!(!out.contains("#EXT-X-ENDLIST"));
    }

    #[test]
    fn what_cannot_be_placed_or_is_not_marked_passes() {
        let variant = fixture("ftv-live-variant-france-2.m3u8");
        assert_eq!(filter(VARIANT, &variant, HEAD), None);
        assert_eq!(filter(&mark(VARIANT, HEAD, HEAD + 10), "segment bytes", HEAD), None);
        let undated = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:1\n#EXTINF:6,\na.ts\n";
        assert_eq!(filter(&mark(VARIANT, 0, 10), undated, 20), None);
        assert_eq!(filter(&mark(VARIANT, HEAD + 3600, HEAD + 4000), &variant, HEAD + 5000), None);
    }

    #[test]
    fn tags_between_segments_stay_with_theirs() {
        let playlist = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:5\n#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:00:00Z\n#EXTINF:10,\na.ts\n#EXT-X-DISCONTINUITY\n#EXTINF:10,\nb.ts\n#EXT-X-ENDLIST\n";
        let out = filter(&mark(VARIANT, 12, 15), playlist, 100).unwrap();
        assert!(out.contains("#EXT-X-MEDIA-SEQUENCE:6\n#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:00:10.000Z\n#EXT-X-DISCONTINUITY\n#EXTINF:10,\nb.ts\n#EXT-X-ENDLIST\n"));
        assert_eq!(out.matches("#EXT-X-ENDLIST").count(), 1);
    }

    #[test]
    fn addresses_resolve_against_the_playlist() {
        let base = "https://h.test/a/b/m.m3u8";
        assert_eq!(absolute(base, "v.m3u8"), "https://h.test/a/b/v.m3u8");
        assert_eq!(absolute(base, "/x/v.m3u8"), "https://h.test/x/v.m3u8");
        assert_eq!(absolute(base, "https://o.test/v.m3u8"), "https://o.test/v.m3u8");
    }

    #[test]
    fn dates_round_trip() {
        assert_eq!(parse_date("2026-12-03T15:25:35.280Z"), Some(1_796_311_535.28));
        assert_eq!(parse_date("2026-12-03T16:25:35+01:00"), Some(1_796_311_535.0));
        assert_eq!(parse_date("2026-12-03T14:25:35-01:00"), Some(1_796_311_535.0));
        assert_eq!(parse_date("2026-12-03T15:25:35"), Some(1_796_311_535.0));
        assert_eq!(parse_date("yesterday"), None);
        assert_eq!(format_date(1_796_311_535.28), "2026-12-03T15:25:35.280Z");
        assert_eq!(format_date(951_782_400.0), "2000-02-29T00:00:00.000Z");
    }
}
