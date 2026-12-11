//! File-backed storage: `<root>/notes/**.md`, `<root>/checklists/**.md`,
//! `<root>/images/*`. One level of category sub-folders is supported.

use crate::md;
use base64::Engine as _;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

#[derive(Debug)]
pub enum Error {
    NotFound,
    Invalid(String),
    Io(io::Error),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound => write!(f, "not found"),
            Error::Invalid(m) => write!(f, "{m}"),
            Error::Io(e) => write!(f, "io error: {e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::NotFound { Error::NotFound } else { Error::Io(e) }
    }
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Note,
    Checklist,
}
impl Kind {
    pub fn dir(self) -> &'static str {
        match self {
            Kind::Note => "notes",
            Kind::Checklist => "checklists",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "note" | "notes" => Some(Kind::Note),
            "checklist" | "checklists" => Some(Kind::Checklist),
            _ => None,
        }
    }
    pub fn view_path(self) -> &'static str {
        match self {
            Kind::Note => "/note",
            Kind::Checklist => "/list",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Doc {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub created: String,
    pub updated: String,
    pub body: String,
}
impl Doc {
    pub fn category(&self) -> Option<&str> {
        self.id.split_once('/').map(|x| x.0)
    }
    pub fn url(&self) -> String {
        format!("{}?id={}", self.kind.view_path(), md::enc(&self.id))
    }
}

pub struct Store {
    root: PathBuf,
    lock: Mutex<()>,
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn time_str(t: SystemTime) -> String {
    chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && !s.starts_with('.')
        && s.chars().all(|c| c.is_alphanumeric() || " -_.()".contains(c))
}

fn valid_id(id: &str) -> Result<()> {
    let parts: Vec<&str> = id.split('/').collect();
    if (1..=2).contains(&parts.len()) && parts.iter().all(|p| valid_segment(p)) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("invalid id '{id}'")))
    }
}

fn split_frontmatter(raw: &str) -> (Vec<(String, String)>, &str) {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    if !(raw.starts_with("---\n") || raw.starts_with("---\r\n")) {
        return (vec![], raw);
    }
    let after = &raw[raw.find('\n').unwrap() + 1..];
    let mut pos = 0;
    for line in after.split_inclusive('\n') {
        if line.trim_end() == "---" {
            let kv = after[..pos]
                .lines()
                .filter_map(|l| l.split_once(':'))
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .collect();
            let body = &after[pos + line.len()..];
            return (kv, body.strip_prefix('\n').unwrap_or(body));
        }
        pos += line.len();
    }
    (vec![], raw)
}

fn unquote(v: &str) -> String {
    if v.starts_with('"') {
        if let Ok(s) = serde_json::from_str::<String>(v) {
            return s;
        }
    }
    v.trim_matches(|c| c == '"' || c == '\'').to_string()
}

fn parse_tags(v: &str) -> Vec<String> {
    if let Ok(t) = serde_json::from_str::<Vec<String>>(v) {
        return t;
    }
    v.trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(unquote)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_doc(kind: Kind, id: &str, raw: &str, mtime: &str) -> Doc {
    let (meta, body) = split_frontmatter(raw);
    let get = |k: &str| meta.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
    let stem = id.rsplit('/').next().unwrap_or(id);
    Doc {
        kind,
        id: id.to_string(),
        title: get("title").map(unquote).filter(|t| !t.is_empty()).unwrap_or_else(|| stem.to_string()),
        tags: get("tags").map(parse_tags).unwrap_or_default(),
        created: get("created").map(unquote).unwrap_or_else(|| mtime.to_string()),
        updated: get("updated").map(unquote).unwrap_or_else(|| mtime.to_string()),
        body: body.to_string(),
    }
}

fn serialize_doc(d: &Doc) -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap();
    let tags = serde_json::to_string(&d.tags).unwrap();
    let mut body = d.body.clone();
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    format!(
        "---\ntitle: {}\ncreated: {}\nupdated: {}\ntags: {}\n---\n\n{}",
        q(&d.title),
        d.created,
        d.updated,
        tags,
        body
    )
}

fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

const MAX_IMAGE: usize = 20 * 1024 * 1024;

pub fn sniff_image(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some(("gif", "image/gif"))
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Store> {
        let root = root.into();
        for d in ["notes", "checklists", "images"] {
            fs::create_dir_all(root.join(d))?;
        }
        Ok(Store { root, lock: Mutex::new(()) })
    }

    fn path(&self, kind: Kind, id: &str) -> Result<PathBuf> {
        valid_id(id)?;
        Ok(self.root.join(kind.dir()).join(format!("{id}.md")))
    }

    fn read(&self, kind: Kind, id: &str) -> Result<Doc> {
        let p = self.path(kind, id)?;
        let raw = fs::read_to_string(&p)?;
        let mtime = fs::metadata(&p)?.modified().map(time_str).unwrap_or_else(|_| now());
        Ok(parse_doc(kind, id, &raw, &mtime))
    }

    pub fn get(&self, kind: Kind, id: &str) -> Result<Doc> {
        self.read(kind, id)
    }

    pub fn all(&self, kind: Kind) -> Vec<Doc> {
        let base = self.root.join(kind.dir());
        let mut out = Vec::new();
        let mut visit = |dir: &Path, prefix: &str| {
            let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
            let mut subdirs = Vec::new();
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() && prefix.is_empty() && valid_segment(&name) {
                    subdirs.push(name);
                } else if ft.is_file() {
                    if let Some(stem) = name.strip_suffix(".md") {
                        let id = format!("{prefix}{stem}");
                        if valid_id(&id).is_ok() {
                            if let Ok(d) = self.read(kind, &id) {
                                out.push(d);
                            }
                        }
                    }
                }
            }
            subdirs
        };
        for sub in visit(&base, "") {
            visit(&base.join(&sub), &format!("{sub}/"));
        }
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then(a.title.cmp(&b.title)));
        out
    }

    pub fn everything(&self) -> Vec<Doc> {
        let mut v = self.all(Kind::Note);
        v.extend(self.all(Kind::Checklist));
        v
    }

    pub fn categories(&self) -> Vec<(String, usize)> {
        let mut m = std::collections::BTreeMap::new();
        for d in self.everything() {
            if let Some(c) = d.category() {
                *m.entry(c.to_string()).or_insert(0) += 1;
            }
        }
        m.into_iter().collect()
    }

    pub fn create(&self, kind: Kind, title: &str, category: Option<&str>, body: &str, tags: Vec<String>) -> Result<Doc> {
        let _g = self.lock.lock().unwrap();
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("title is empty".into()));
        }
        let cat = category.map(str::trim).filter(|c| !c.is_empty()).map(md::slugify);
        let slug: String = md::slugify(title).chars().take(80).collect();
        let dir = match &cat {
            Some(c) => self.root.join(kind.dir()).join(c),
            None => self.root.join(kind.dir()),
        };
        fs::create_dir_all(&dir)?;
        let prefix = cat.map(|c| format!("{c}/")).unwrap_or_default();
        let mut n = 1;
        let id = loop {
            let s = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };
            if !dir.join(format!("{s}.md")).exists() {
                break format!("{prefix}{s}");
            }
            n += 1;
        };
        let t = now();
        let doc = Doc {
            kind,
            id: id.clone(),
            title: title.to_string(),
            tags: clean_tags(tags),
            created: t.clone(),
            updated: t,
            body: body.to_string(),
        };
        write_atomic(&self.path(kind, &id)?, serialize_doc(&doc).as_bytes())?;
        Ok(doc)
    }

    /// Read-modify-write under the store lock.
    pub fn modify(&self, kind: Kind, id: &str, f: impl FnOnce(&mut Doc) -> Result<()>) -> Result<Doc> {
        let _g = self.lock.lock().unwrap();
        let mut d = self.read(kind, id)?;
        let before = (d.title.clone(), d.tags.clone(), d.body.clone());
        f(&mut d)?;
        if before != (d.title.clone(), d.tags.clone(), d.body.clone()) {
            d.updated = now();
            write_atomic(&self.path(kind, id)?, serialize_doc(&d).as_bytes())?;
        }
        Ok(d)
    }

    pub fn delete(&self, kind: Kind, id: &str) -> Result<()> {
        let _g = self.lock.lock().unwrap();
        let p = self.path(kind, id)?;
        fs::remove_file(&p)?;
        if id.contains('/') {
            if let Some(dir) = p.parent() {
                let _ = fs::remove_dir(dir); // only succeeds when empty
            }
        }
        Ok(())
    }

    /// Resolve a wikilink target (title, id or slug) to a document.
    pub fn resolve(&self, target: &str) -> Option<Doc> {
        resolve_in(&self.everything(), target).cloned()
    }

    pub fn backlinks(&self, doc: &Doc) -> Vec<Doc> {
        let all = self.everything();
        all.iter()
            .filter(|d| !(d.kind == doc.kind && d.id == doc.id))
            .filter(|d| {
                md::wikilinks(&d.body)
                    .iter()
                    .any(|t| resolve_in(&all, t).is_some_and(|r| r.kind == doc.kind && r.id == doc.id))
            })
            .cloned()
            .collect()
    }

    pub fn search(&self, query: &str, kind: Option<Kind>) -> Vec<(Doc, String)> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        if terms.is_empty() {
            return vec![];
        }
        let docs = match kind {
            Some(k) => self.all(k),
            None => self.everything(),
        };
        let mut hits: Vec<(usize, Doc, String)> = Vec::new();
        for d in docs {
            let title = d.title.to_lowercase();
            let body = d.body.to_lowercase();
            let tags = d.tags.join(" ").to_lowercase();
            if !terms.iter().all(|t| title.contains(t) || body.contains(t) || tags.contains(t)) {
                continue;
            }
            let score: usize = terms
                .iter()
                .map(|t| title.contains(t.as_str()) as usize * 10 + tags.contains(t.as_str()) as usize * 5 + body.matches(t.as_str()).count())
                .sum();
            let snippet = d
                .body
                .lines()
                .find(|l| terms.iter().any(|t| l.to_lowercase().contains(t)))
                .map(|l| l.trim().chars().take(160).collect())
                .unwrap_or_default();
            hits.push((score, d, snippet));
        }
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        hits.into_iter().map(|(_, d, s)| (d, s)).collect()
    }

    // ---- images ----

    pub fn save_image(&self, bytes: &[u8]) -> Result<String> {
        if bytes.len() > MAX_IMAGE {
            return Err(Error::Invalid("image larger than 20 MB".into()));
        }
        let (ext, _) = sniff_image(bytes).ok_or_else(|| Error::Invalid("unsupported image type (png, jpeg, gif, webp)".into()))?;
        let name = format!("{}.{ext}", &hex(&Sha256::digest(bytes))[..24]);
        let p = self.root.join("images").join(&name);
        if !p.exists() {
            fs::write(p, bytes)?;
        }
        Ok(name)
    }

    pub fn read_image(&self, name: &str) -> Result<(Vec<u8>, &'static str)> {
        let ok = name.len() < 64
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
            && !name.starts_with('.')
            && name.matches('.').count() == 1;
        if !ok {
            return Err(Error::NotFound);
        }
        let bytes = fs::read(self.root.join("images").join(name))?;
        let (_, mime) = sniff_image(&bytes).ok_or(Error::NotFound)?;
        Ok((bytes, mime))
    }

    /// Replace `(image:N)` placeholders (indexes into `images`) and inline
    /// `data:image/...;base64,` URIs with stored `/images/<name>` URLs.
    pub fn localize_images(&self, content: &str, images: &[Vec<u8>]) -> Result<String> {
        let mut out = content.to_string();
        for (n, bytes) in images.iter().enumerate() {
            let name = self.save_image(bytes)?;
            out = out.replace(&format!("(image:{n})"), &format!("(/images/{name})"));
            out = out.replace(&format!("\"image:{n}\""), &format!("\"/images/{name}\""));
        }
        let mut res = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(p) = rest.find("data:image/") {
            res.push_str(&rest[..p]);
            let tail = &rest[p..];
            let end = tail.find(|c: char| c == ')' || c == '"' || c == '\'' || c == '>' || c.is_whitespace()).unwrap_or(tail.len());
            let uri = &tail[..end];
            match uri.split_once(";base64,") {
                Some((_, b64)) => {
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(b64)
                        .map_err(|e| Error::Invalid(format!("bad base64 image data: {e}")))?;
                    res.push_str(&format!("/images/{}", self.save_image(&bytes)?));
                }
                None => res.push_str(uri),
            }
            rest = &tail[end..];
        }
        res.push_str(rest);
        Ok(res)
    }
}

pub fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim().trim_start_matches('#').to_string();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

pub fn resolve_in<'a>(docs: &'a [Doc], target: &str) -> Option<&'a Doc> {
    let t = target.trim().to_lowercase();
    let slug = md::slugify(target);
    let pick = |f: &dyn Fn(&Doc) -> bool| {
        docs.iter().filter(|d| d.kind == Kind::Note).find(|d| f(d)).or_else(|| docs.iter().find(|d| f(d)))
    };
    pick(&|d| d.title.to_lowercase() == t)
        .or_else(|| pick(&|d| d.id.to_lowercase() == t))
        .or_else(|| pick(&|d| d.id.rsplit('/').next().is_some_and(|s| s == slug)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> Store {
        let dir = std::env::temp_dir().join(format!("sn-test-{}-{}", std::process::id(), rand_name()));
        Store::open(dir).unwrap()
    }
    fn rand_name() -> String {
        format!("{:?}", std::time::Instant::now()).replace(|c: char| !c.is_alphanumeric(), "")
    }

    #[test]
    fn roundtrip_and_ids() {
        let s = tmp();
        let d = s.create(Kind::Note, "Hello \"World\"", Some("Work Stuff"), "body\n", vec!["a".into(), "#b".into()]).unwrap();
        assert_eq!(d.id, "work-stuff/hello-world");
        let d2 = s.create(Kind::Note, "Hello World", Some("Work Stuff"), "", vec![]).unwrap();
        assert_eq!(d2.id, "work-stuff/hello-world-2");
        let r = s.get(Kind::Note, &d.id).unwrap();
        assert_eq!(r.title, "Hello \"World\"");
        assert_eq!(r.tags, vec!["a", "b"]);
        assert_eq!(r.body, "body\n");
        assert!(s.get(Kind::Note, "../etc/passwd").is_err());
        assert!(s.get(Kind::Note, "a/b/c").is_err());
        s.delete(Kind::Note, &d.id).unwrap();
        assert!(matches!(s.get(Kind::Note, &d.id), Err(Error::NotFound)));
    }

    #[test]
    fn external_file_without_frontmatter() {
        let s = tmp();
        fs::write(s.root.join("notes/plain.md"), "# Just text\n").unwrap();
        let d = s.get(Kind::Note, "plain").unwrap();
        assert_eq!(d.title, "plain");
        assert_eq!(d.body, "# Just text\n");
        assert_eq!(s.all(Kind::Note).len(), 1);
    }

    #[test]
    fn backlinks_and_search() {
        let s = tmp();
        let a = s.create(Kind::Note, "Alpha", None, "hello world", vec![]).unwrap();
        s.create(Kind::Note, "Beta", None, "links to [[alpha]]", vec![]).unwrap();
        s.create(Kind::Checklist, "Todo", None, "- [ ] see [[Alpha]]\n", vec![]).unwrap();
        assert_eq!(s.backlinks(&a).len(), 2);
        assert_eq!(s.search("world", None).len(), 1);
        assert_eq!(s.resolve("ALPHA").unwrap().id, "alpha");
    }

    #[test]
    fn images() {
        let s = tmp();
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==")
            .unwrap();
        let out = s
            .localize_images("a ![x](image:0) b ![y](data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==)", &[png])
            .unwrap();
        assert!(!out.contains("data:") && !out.contains("image:0"));
        let name = out.split("/images/").nth(1).unwrap().split(')').next().unwrap();
        assert_eq!(s.read_image(name).unwrap().1, "image/png");
        assert!(s.save_image(b"not an image").is_err());
        assert!(s.read_image("../x.png").is_err());
    }
}
