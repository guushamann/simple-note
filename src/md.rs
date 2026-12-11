//! Markdown rendering, wikilinks and small text helpers.

use pulldown_cmark::{html, Options, Parser};

/// Percent-encode everything except unreserved characters.
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "untitled".into() } else { out }
}

/// Split the inside of `[[target|label]]` into (target, label).
pub fn split_wikilink(inner: &str) -> (&str, &str) {
    match inner.split_once('|') {
        Some((t, l)) => (t.trim(), l.trim()),
        None => (inner.trim(), inner.trim()),
    }
}

/// Replace every `[[...]]` outside code with `f(target, label)`.
pub fn map_wikilinks(body: &str, mut f: impl FnMut(&str, &str) -> String) -> String {
    let mut out = String::with_capacity(body.len());
    let mut fence: Option<(char, usize)> = None;
    for line in body.split_inclusive('\n') {
        let t = line.trim_start();
        let marker = if t.starts_with("```") { Some('`') } else if t.starts_with("~~~") { Some('~') } else { None };
        if let Some(m) = marker {
            let n = t.chars().take_while(|c| *c == m).count();
            match fence {
                None => fence = Some((m, n)),
                Some((fm, fnn)) if fm == m && n >= fnn && t[n..].trim().is_empty() => fence = None,
                _ => {}
            }
            out.push_str(line);
            continue;
        }
        if fence.is_some() {
            out.push_str(line);
            continue;
        }
        map_line(line, &mut f, &mut out);
    }
    out
}

fn map_line(line: &str, f: &mut impl FnMut(&str, &str) -> String, out: &mut String) {
    let b = line.as_bytes();
    let (mut i, mut last) = (0, 0);
    while i < b.len() {
        if b[i] == b'`' {
            let n = b[i..].iter().take_while(|c| **c == b'`').count();
            let run = &line[i..i + n];
            match line[i + n..].find(run) {
                Some(p) => i += n + p + n,
                None => i += n,
            }
        } else if b[i] == b'[' && b.get(i + 1) == Some(&b'[') {
            if let Some(p) = line[i + 2..].find("]]") {
                let inner = &line[i + 2..i + 2 + p];
                if !inner.trim().is_empty() && !inner.contains('[') && !inner.contains('\n') {
                    out.push_str(&line[last..i]);
                    let (t, l) = split_wikilink(inner);
                    out.push_str(&f(t, l));
                    i += 2 + p + 2;
                    last = i;
                    continue;
                }
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    out.push_str(&line[last..]);
}

pub fn wikilinks(body: &str) -> Vec<String> {
    let mut v = Vec::new();
    map_wikilinks(body, |t, _| {
        v.push(t.to_string());
        String::new()
    });
    v
}

fn escape_label(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if "\\*_`<>&[]!".contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// Render Markdown (GFM) to sanitized HTML. `resolve` maps a wikilink
/// target to a URL; unresolved targets point at `/wiki?t=...`.
pub fn render(body: &str, resolve: &dyn Fn(&str) -> Option<String>) -> String {
    let pre = map_wikilinks(body, |target, label| {
        let url = resolve(target).unwrap_or_else(|| format!("/wiki?t={}", enc(target)));
        format!("[{}]({})", escape_label(label), url)
    });
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES;
    let mut raw = String::new();
    html::push_html(&mut raw, Parser::new_ext(&pre, opts));
    ammonia::Builder::default()
        .add_tags(["input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("code", ["class"])
        .clean(&raw)
        .to_string()
}

/// Undo escaping some serializers apply to wikilink brackets.
pub fn unescape_wikilinks(body: &str) -> String {
    body.replace("\\[\\[", "[[").replace("\\]\\]", "]]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikilinks_skip_code() {
        let b = "see [[Alpha]] and [[Beta|b]]\n`[[no]]`\n```\n[[nope]]\n```\n[[Gamma]]";
        assert_eq!(wikilinks(b), vec!["Alpha", "Beta", "Gamma"]);
    }

    #[test]
    fn render_links_and_sanitizes() {
        let h = render("[[Alpha]] <script>x</script> - [x] a", &|t| (t == "Alpha").then(|| "/note?id=alpha".into()));
        assert!(h.contains("href=\"/note?id=alpha\""));
        assert!(!h.contains("<script"));
        let h = render("[[Nope]]", &|_| None);
        assert!(h.contains("/wiki?t=Nope"));
    }

    #[test]
    fn mermaid_fence_survives() {
        let h = render("```mermaid\nflowchart TD\n  A-->B\n```", &|_| None);
        assert!(h.contains("language-mermaid"), "{h}");
        assert!(h.contains("A--&gt;B"));
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Hello, World!"), "hello-world");
        assert_eq!(slugify("  "), "untitled");
    }
}
