//! Just enough HTML reading to lift a value out of a player page.

/// The value of attribute `name` in the first tag that contains `marker`, entities `&amp;` and `&quot;` decoded.
pub fn attribute(html: &str, marker: &str, name: &str) -> Option<String> {
    let at = html.find(marker)?;
    let start = html[..at].rfind('<')?;
    let end = at + html[at..].find('>')?;
    let tag = &html[start..end];
    let after = tag.find(&format!(" {name}="))? + name.len() + 2;
    let quote = tag[after..].chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let value = &tag[after + 1..];
    let value = &value[..value.find(quote)?];
    Some(value.replace("&quot;", "\"").replace("&amp;", "&"))
}

/// The text between the first `start` and the next `end`.
pub fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let len = text[from..].find(end)?;
    Some(&text[from..from + len])
}

/// The flight data a server-rendered Next.js page carries in its `self.__next_f.push` scripts, joined.
pub fn flight(html: &str) -> String {
    const PUSH: &str = "self.__next_f.push([1,";
    const END: &str = "])</script>";
    let mut data = String::new();
    let mut rest = html;
    while let Some(at) = rest.find(PUSH) {
        rest = &rest[at + PUSH.len()..];
        let Some(end) = rest.find(END) else { break };
        if let Ok(chunk) = serde_json::from_str::<String>(&rest[..end]) {
            data.push_str(&chunk);
        }
        rest = &rest[end..];
    }
    data
}

/// The JSON rows of flight data, in order. A row is `<id>:` then its JSON up to the end of the line, or a text row,
/// `<id>:T<hex byte length>,` then that many bytes with no line end, which is skipped.
pub fn flight_rows(data: &str) -> Vec<&str> {
    let mut rows = Vec::new();
    let mut rest = data;
    while let Some(colon) = rest.find(':') {
        let row = &rest[colon + 1..];
        if let Some(text) = row.strip_prefix('T') {
            let Some((len, after)) = text.split_once(',') else { break };
            let Some(after) = usize::from_str_radix(len, 16).ok().and_then(|len| after.get(len..)) else { break };
            rest = after;
            continue;
        }
        let end = row.find('\n').unwrap_or(row.len());
        if row.starts_with(['[', '{']) {
            rows.push(&row[..end]);
        }
        rest = row.get(end + 1..).unwrap_or_default();
    }
    rows
}

/// `https://host` of an address.
pub fn origin(url: &str) -> Option<&str> {
    let scheme = url.find("://")? + 3;
    let end = url[scheme..].find('/').map_or(url.len(), |i| scheme + i);
    Some(&url[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_attribute_of_the_marked_tag() {
        let html = r#"<p data-x="no"></p><div id="a" class="player box" data-url="/v.php?a=1&amp;b=2" data-q='it''s'>"#;
        assert_eq!(attribute(html, "player box", "data-url").as_deref(), Some("/v.php?a=1&b=2"));
        assert_eq!(attribute(html, "player box", "data-q").as_deref(), Some("it"));
        assert_eq!(attribute(html, "player box", "data-x"), None);
        assert_eq!(attribute(html, "missing", "data-url"), None);
        assert_eq!(attribute(r#"<a b=c d="e">"#, "d=", "b"), None);
        assert_eq!(attribute("player>", "player", "data-url"), None);
        assert_eq!(attribute(r#"<a player data-url="open>"#, "player", "data-url"), None);
        assert_eq!(attribute("<a player data-url=&quot;x&quot;>", "player", "data-url"), None);
    }

    #[test]
    fn reads_between_markers() {
        assert_eq!(between("a[b]c", "[", "]"), Some("b"));
        assert_eq!(between("a[b", "[", "]"), None);
        assert_eq!(between("ab", "[", "]"), None);
    }

    #[test]
    fn joins_the_flight_chunks_and_reads_its_json_rows() {
        let html = concat!(
            r#"<script>self.__next_f.push([0])</script><script>self.__next_f.push([1,"1:[\"a\"]\n2:T4,é\nb"])</script>"#,
            r#"<script>self.__next_f.push([1,"3:{\"k\":1}\n4:\"$S\"\n:HL[\"x\"]\n5:{\"z\":"])</script>"#,
            r#"<script>self.__next_f.push([1,bad])</script><script>self.__next_f.push([1,"2}"])</script>"#,
        );
        let data = flight(html);
        assert_eq!(data, "1:[\"a\"]\n2:T4,é\nb3:{\"k\":1}\n4:\"$S\"\n:HL[\"x\"]\n5:{\"z\":2}");
        assert_eq!(flight_rows(&data), ["[\"a\"]", "{\"k\":1}", "{\"z\":2}"]);
        assert_eq!(flight("<script>self.__next_f.push([1,\"1:[]\""), "");
    }

    #[test]
    fn a_broken_text_row_ends_the_rows() {
        assert_eq!(flight_rows("1:[1]\n2:T9,ab\n3:[2]"), ["[1]"]);
        assert_eq!(flight_rows("1:[1]\n2:Tzz,ab"), ["[1]"]);
        assert_eq!(flight_rows("1:[1]\n2:T4"), ["[1]"]);
        assert_eq!(flight_rows("1:T3,éa"), Vec::<&str>::new());
        assert_eq!(flight_rows("1:T1,éa\n2:[1]"), Vec::<&str>::new());
    }

    #[test]
    fn origins() {
        assert_eq!(origin("https://www.tv7.fr/a/b?c"), Some("https://www.tv7.fr"));
        assert_eq!(origin("https://www.tv7.fr"), Some("https://www.tv7.fr"));
        assert_eq!(origin("tv7.fr"), None);
    }
}
