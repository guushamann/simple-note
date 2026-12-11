//! Checklists are Markdown task lists. Items are addressed by their
//! index among task lines; sub-tasks are indented by two spaces.

use crate::store::{Error, Result};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub idx: usize,
    #[serde(skip)]
    pub line: usize,
    pub indent: usize,
    pub done: bool,
    pub text: String,
}

fn parse_line(l: &str) -> Option<(usize, bool, String)> {
    let t = l.trim_start_matches([' ', '\t']);
    let cols: usize = l[..l.len() - t.len()].chars().map(|c| if c == '\t' { 2 } else { 1 }).sum();
    let r = t.strip_prefix("- ").or_else(|| t.strip_prefix("* "))?;
    let (done, text) = if let Some(x) = r.strip_prefix("[ ]") {
        (false, x)
    } else if let Some(x) = r.strip_prefix("[x]").or_else(|| r.strip_prefix("[X]")) {
        (true, x)
    } else {
        return None;
    };
    if !text.is_empty() && !text.starts_with(' ') {
        return None;
    }
    Some((cols / 2, done, text.trim().to_string()))
}

fn fmt(indent: usize, done: bool, text: &str) -> String {
    format!("{}- [{}] {}", "  ".repeat(indent), if done { 'x' } else { ' ' }, text)
}

fn lines(body: &str) -> Vec<String> {
    body.lines().map(str::to_string).collect()
}

fn join(lines: &[String]) -> String {
    if lines.is_empty() { String::new() } else { lines.join("\n") + "\n" }
}

pub fn parse(body: &str) -> Vec<Item> {
    let mut v = Vec::new();
    for (line, l) in body.lines().enumerate() {
        if let Some((indent, done, text)) = parse_line(l) {
            v.push(Item { idx: v.len(), line, indent, done, text });
        }
    }
    v
}

pub fn progress(items: &[Item]) -> (usize, usize) {
    (items.iter().filter(|i| i.done).count(), items.len())
}

fn clean(text: &str) -> Result<String> {
    let t = text.replace(['\n', '\r'], " ");
    let t = t.trim();
    if t.is_empty() { Err(Error::Invalid("item text is empty".into())) } else { Ok(t.to_string()) }
}

fn get(items: &[Item], idx: usize) -> Result<&Item> {
    items.get(idx).ok_or(Error::NotFound)
}

/// Last item index belonging to the block started by `i` (the item + its sub-tasks).
fn block_end(items: &[Item], i: usize) -> usize {
    let mut j = i;
    while j + 1 < items.len() && items[j + 1].indent > items[i].indent {
        j += 1;
    }
    j
}

pub fn set_done(body: &str, idx: usize, done: Option<bool>) -> Result<String> {
    let items = parse(body);
    let it = get(&items, idx)?;
    let mut ls = lines(body);
    ls[it.line] = fmt(it.indent, done.unwrap_or(!it.done), &it.text);
    Ok(join(&ls))
}

pub fn edit(body: &str, idx: usize, text: &str) -> Result<String> {
    let items = parse(body);
    let it = get(&items, idx)?;
    let mut ls = lines(body);
    ls[it.line] = fmt(it.indent, it.done, &clean(text)?);
    Ok(join(&ls))
}

pub fn add(body: &str, text: &str, parent: Option<usize>) -> Result<String> {
    let text = clean(text)?;
    let items = parse(body);
    let mut ls = lines(body);
    match parent {
        Some(p) => {
            let par = get(&items, p)?;
            let end = &items[block_end(&items, p)];
            ls.insert(end.line + 1, fmt(par.indent + 1, false, &text));
        }
        None => {
            let at = items.last().map(|i| block_end(&items, i.idx)).map(|e| items[e].line + 1).unwrap_or(ls.len());
            ls.insert(at, fmt(0, false, &text));
        }
    }
    Ok(join(&ls))
}

/// Removes the item and its sub-tasks.
pub fn remove(body: &str, idx: usize) -> Result<String> {
    let items = parse(body);
    get(&items, idx)?;
    let (s, e) = (items[idx].line, items[block_end(&items, idx)].line);
    let mut ls = lines(body);
    ls.drain(s..=e);
    Ok(join(&ls))
}

/// Move the block at `from` so it sits before item `to` (`to == len` appends).
pub fn move_item(body: &str, from: usize, to: usize) -> Result<String> {
    let items = parse(body);
    get(&items, from)?;
    if to > items.len() {
        return Err(Error::NotFound);
    }
    let e = block_end(&items, from);
    if to >= from && to <= e + 1 {
        return Ok(body.to_string());
    }
    let target = if to == items.len() { items[items.len() - 1].line + 1 } else { items[to].line };
    let (s, el) = (items[from].line, items[e].line);
    let mut ls = lines(body);
    let block: Vec<String> = ls.drain(s..=el).collect();
    let at = if target > s { target - block.len() } else { target };
    for (k, l) in block.into_iter().enumerate() {
        ls.insert(at + k, l);
    }
    Ok(join(&ls))
}

pub fn indent(body: &str, idx: usize, delta: i32) -> Result<String> {
    let items = parse(body);
    let it = get(&items, idx)?;
    let new = it.indent as i32 + delta;
    let max = if idx == 0 { 0 } else { items[idx - 1].indent as i32 + 1 };
    if new < 0 || new > max {
        return Ok(body.to_string());
    }
    let shift = new - it.indent as i32;
    let mut ls = lines(body);
    for i in idx..=block_end(&items, idx) {
        let x = &items[i];
        ls[x.line] = fmt((x.indent as i32 + shift) as usize, x.done, &x.text);
    }
    Ok(join(&ls))
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: &str = "intro\n- [ ] a\n  - [x] a1\n- [ ] b\n- [x] c\n";

    #[test]
    fn parse_and_progress() {
        let it = parse(B);
        assert_eq!(it.len(), 4);
        assert_eq!(it[1].indent, 1);
        assert_eq!(progress(&it), (2, 4));
    }

    #[test]
    fn toggle_add_edit_remove() {
        assert!(set_done(B, 0, None).unwrap().contains("- [x] a\n"));
        assert!(add(B, "d", None).unwrap().ends_with("- [x] c\n- [ ] d\n"));
        assert!(add(B, "a2", Some(0)).unwrap().contains("  - [x] a1\n  - [ ] a2\n- [ ] b"));
        assert!(edit(B, 2, "bee").unwrap().contains("- [ ] bee"));
        assert_eq!(remove(B, 0).unwrap(), "intro\n- [ ] b\n- [x] c\n");
        assert!(set_done(B, 9, None).is_err());
    }

    #[test]
    fn moving_blocks() {
        assert_eq!(move_item(B, 0, 4).unwrap(), "intro\n- [ ] b\n- [x] c\n- [ ] a\n  - [x] a1\n");
        assert_eq!(move_item(B, 3, 0).unwrap(), "intro\n- [x] c\n- [ ] a\n  - [x] a1\n- [ ] b\n");
        assert_eq!(move_item(B, 2, 0).unwrap(), "intro\n- [ ] b\n- [ ] a\n  - [x] a1\n- [x] c\n");
        assert_eq!(move_item(B, 0, 1).unwrap(), B);
    }

    #[test]
    fn indenting() {
        assert!(indent(B, 2, 1).unwrap().contains("  - [ ] b"));
        assert_eq!(indent(B, 0, 1).unwrap(), B);
        assert!(indent(B, 1, -1).unwrap().contains("\n- [x] a1"));
    }
}
