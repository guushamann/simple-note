use crate::{
    auth::{self, Auth},
    checklist, mcp, md,
    store::{self, Doc, Kind, Store},
    views::{self, Side},
};
use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Form, Json, Router,
};
use maud::Markup;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(RustEmbed)]
#[folder = "assets/"]
struct Assets;

#[derive(Clone)]
pub struct App {
    store: Arc<Store>,
    auth: Arc<Auth>,
    fails: Arc<Mutex<Vec<Instant>>>,
}

impl App {
    pub fn new(store: Arc<Store>, auth: Arc<Auth>) -> App {
        App { store, auth, fails: Default::default() }
    }
    fn side(&self, active: Option<&str>) -> Side {
        Side { cats: self.store.categories(), active: active.map(str::to_string) }
    }
}

pub struct AppError(StatusCode, String);
impl From<store::Error> for AppError {
    fn from(e: store::Error) -> Self {
        let code = match e {
            store::Error::NotFound => StatusCode::NOT_FOUND,
            store::Error::Invalid(_) => StatusCode::BAD_REQUEST,
            store::Error::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        AppError(code, e.to_string())
    }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}
type Res<T = Markup> = Result<T, AppError>;

fn bad(m: &str) -> AppError {
    AppError(StatusCode::BAD_REQUEST, m.into())
}

pub fn router(app: App) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/login", get(login_page).post(login_post))
        .route("/logout", post(logout))
        .route("/new", post(new_doc))
        .route("/delete", post(delete_doc))
        .route("/rename", post(rename))
        .route("/search", get(search))
        .route("/wiki", get(wiki))
        .route("/note", get(note_view))
        .route("/note/edit", get(note_edit))
        .route("/note/save", post(note_save))
        .route("/list", get(list_view))
        .route("/list/{op}", post(list_op))
        .route("/api/images", post(upload_image))
        .route("/images/{name}", get(image_get))
        .route("/mcp", post(mcp_post).get(|| async { StatusCode::METHOD_NOT_ALLOWED }))
        .route("/assets/{*path}", get(asset))
        .route("/manifest.json", get(|h: HeaderMap| async move { serve_asset("manifest.json", &h) }))
        .route("/sw.js", get(|h: HeaderMap| async move { serve_asset("sw.js", &h) }))
        .layer(DefaultBodyLimit::max(25 << 20))
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .layer(middleware::from_fn(security_headers))
        .with_state(app)
}

// ---------- middleware ----------

fn cookie_value(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

async fn guard(State(app): State<App>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if path == "/login" || path.starts_with("/assets/") || path == "/manifest.json" || path == "/sw.js" {
        return next.run(req).await;
    }
    let h = req.headers();
    let cookie_ok = cookie_value(h, auth::COOKIE).is_some_and(|v| app.auth.verify_session(&v));
    let bearer = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    if cookie_ok || bearer.is_some_and(|t| app.auth.verify_token(t)) {
        return next.run(req).await;
    }
    if path == "/mcp" || path.starts_with("/api/") || bearer.is_some() {
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Bearer")], Json(json!({ "error": "unauthorized" }))).into_response();
    }
    if h.contains_key("hx-request") {
        return (StatusCode::OK, [("HX-Redirect", "/login")]).into_response();
    }
    Redirect::to("/login").into_response()
}

async fn security_headers(req: Request, next: Next) -> Response {
    let mut r = next.run(req).await;
    let h = r.headers_mut();
    for (k, v) in [
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
        (
            "content-security-policy",
            "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self'; frame-ancestors 'none'; form-action 'self'",
        ),
    ] {
        h.insert(header::HeaderName::from_static(k), HeaderValue::from_static(v));
    }
    r
}

// ---------- auth pages ----------

async fn login_page() -> Markup {
    views::login(None)
}

#[derive(Deserialize)]
struct LoginForm {
    user: String,
    password: String,
}

fn set_cookie(app: &App, value: &str, max_age: u64) -> String {
    format!(
        "{}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{}",
        auth::COOKIE,
        if app.auth.secure { "; Secure" } else { "" }
    )
}

async fn login_post(State(app): State<App>, Form(f): Form<LoginForm>) -> Response {
    {
        let mut fails = app.fails.lock().unwrap();
        fails.retain(|t| t.elapsed() < Duration::from_secs(60));
        if fails.len() >= 5 {
            return (StatusCode::TOO_MANY_REQUESTS, views::login(Some("Too many attempts, wait a minute."))).into_response();
        }
    }
    if app.auth.check_login(&f.user, &f.password) {
        app.fails.lock().unwrap().clear();
        ([(header::SET_COOKIE, set_cookie(&app, &app.auth.new_session(), auth::SESSION_SECS))], Redirect::to("/")).into_response()
    } else {
        app.fails.lock().unwrap().push(Instant::now());
        (StatusCode::UNAUTHORIZED, views::login(Some("Invalid username or password."))).into_response()
    }
}

async fn logout(State(app): State<App>) -> Response {
    ([(header::SET_COOKIE, set_cookie(&app, "", 0))], Redirect::to("/login")).into_response()
}

// ---------- pages ----------

async fn index(State(app): State<App>, Query(q): Query<HashMap<String, String>>) -> Markup {
    let cat = q.get("cat").map(String::as_str);
    let f = |v: Vec<Doc>| v.into_iter().filter(|d| cat.is_none() || d.category() == cat).collect::<Vec<_>>();
    let (notes, lists) = (f(app.store.all(Kind::Note)), f(app.store.all(Kind::Checklist)));
    views::page("Home", &app.side(cat), views::home(cat, &notes, &lists))
}

#[derive(Deserialize)]
struct NewForm {
    kind: String,
    title: String,
    category: Option<String>,
}

async fn new_doc(State(app): State<App>, Form(f): Form<NewForm>) -> Res<Redirect> {
    let kind = Kind::parse(&f.kind).ok_or_else(|| bad("bad kind"))?;
    let d = app.store.create(kind, &f.title, f.category.as_deref(), "", vec![])?;
    Ok(Redirect::to(&match kind {
        Kind::Note => format!("/note/edit?id={}", md::enc(&d.id)),
        Kind::Checklist => d.url(),
    }))
}

#[derive(Deserialize)]
struct IdQuery {
    id: String,
}

#[derive(Deserialize)]
struct KindId {
    kind: String,
    id: String,
    title: Option<String>,
}

async fn delete_doc(State(app): State<App>, Form(f): Form<KindId>) -> Res<Redirect> {
    app.store.delete(Kind::parse(&f.kind).ok_or_else(|| bad("bad kind"))?, &f.id)?;
    Ok(Redirect::to("/"))
}

async fn rename(State(app): State<App>, Form(f): Form<KindId>) -> Res<StatusCode> {
    let title = f.title.unwrap_or_default().trim().to_string();
    if title.is_empty() {
        return Err(bad("title is empty"));
    }
    app.store.modify(Kind::parse(&f.kind).ok_or_else(|| bad("bad kind"))?, &f.id, |d| {
        d.title = title;
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn search(State(app): State<App>, Query(q): Query<HashMap<String, String>>) -> Markup {
    let query = q.get("q").cloned().unwrap_or_default();
    let hits = app.store.search(&query, None);
    views::page("Search", &app.side(None), views::search(&query, &hits))
}

async fn wiki(State(app): State<App>, Query(q): Query<HashMap<String, String>>) -> Response {
    let t = q.get("t").cloned().unwrap_or_default();
    match app.store.resolve(&t) {
        Some(d) => Redirect::to(&d.url()).into_response(),
        None => views::page("Not found", &app.side(None), views::wiki_missing(&t)).into_response(),
    }
}

async fn note_view(State(app): State<App>, Query(q): Query<IdQuery>) -> Res {
    let d = app.store.get(Kind::Note, &q.id)?;
    let all = app.store.everything();
    let html = md::render(&d.body, &|t| store::resolve_in(&all, t).map(|r| r.url()));
    let back: Vec<Doc> = all
        .iter()
        .filter(|o| !(o.kind == d.kind && o.id == d.id))
        .filter(|o| md::wikilinks(&o.body).iter().any(|t| store::resolve_in(&all, t).is_some_and(|r| r.kind == d.kind && r.id == d.id)))
        .cloned()
        .collect();
    Ok(views::page(&d.title, &app.side(d.category()), views::note_view(&d, &html, &back)))
}

async fn note_edit(State(app): State<App>, Query(q): Query<IdQuery>) -> Res {
    let d = app.store.get(Kind::Note, &q.id)?;
    Ok(views::page(&format!("Editing {}", d.title), &app.side(d.category()), views::note_edit(&d)))
}

#[derive(Deserialize)]
struct SaveReq {
    id: String,
    title: Option<String>,
    tags: Option<String>,
    body: Option<String>,
}

async fn note_save(State(app): State<App>, Json(r): Json<SaveReq>) -> Res<Json<serde_json::Value>> {
    let d = app.store.modify(Kind::Note, &r.id, |d| {
        if let Some(t) = r.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            d.title = t.to_string();
        }
        if let Some(t) = &r.tags {
            d.tags = store::clean_tags(t.split(',').map(str::to_string).collect());
        }
        if let Some(b) = &r.body {
            d.body = md::unescape_wikilinks(b);
        }
        Ok(())
    })?;
    Ok(Json(json!({ "updated": d.updated })))
}

// ---------- checklists ----------

async fn list_view(State(app): State<App>, Query(q): Query<IdQuery>) -> Res {
    let d = app.store.get(Kind::Checklist, &q.id)?;
    Ok(views::page(&d.title, &app.side(d.category()), views::checklist_view(&d)))
}

#[derive(Deserialize)]
struct ListOp {
    id: String,
    idx: Option<usize>,
    text: Option<String>,
    from: Option<usize>,
    to: Option<usize>,
    delta: Option<i32>,
    parent: Option<usize>,
}

async fn list_op(State(app): State<App>, Path(op): Path<String>, Form(f): Form<ListOp>) -> Res {
    let need = |v: Option<usize>| v.ok_or(store::Error::Invalid("missing index".into()));
    let text = f.text.clone().unwrap_or_default();
    let d = app.store.modify(Kind::Checklist, &f.id, |d| {
        d.body = match op.as_str() {
            "toggle" => checklist::set_done(&d.body, need(f.idx)?, None)?,
            "edit" => checklist::edit(&d.body, need(f.idx)?, &text)?,
            "add" => {
                if text.trim().is_empty() {
                    return Ok(());
                }
                checklist::add(&d.body, &text, f.parent)?
            }
            "remove" => checklist::remove(&d.body, need(f.idx)?)?,
            "move" => checklist::move_item(&d.body, need(f.from)?, need(f.to)?)?,
            "indent" => checklist::indent(&d.body, need(f.idx)?, f.delta.unwrap_or(1))?,
            _ => return Err(store::Error::NotFound),
        };
        Ok(())
    })?;
    Ok(views::checklist_fragment(&d))
}

// ---------- images, assets, mcp ----------

async fn upload_image(State(app): State<App>, body: Bytes) -> Res<Json<serde_json::Value>> {
    let name = app.store.save_image(&body)?;
    Ok(Json(json!({ "url": format!("/images/{name}"), "markdown": format!("![image](/images/{name})") })))
}

async fn image_get(State(app): State<App>, Path(name): Path<String>) -> Res<Response> {
    let (bytes, mime) = app.store.read_image(&name)?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], bytes).into_response())
}

fn serve_asset(path: &str, req_headers: &HeaderMap) -> Response {
    match Assets::get(path) {
        Some(f) => {
            let etag = format!("\"{}\"", f.metadata.sha256_hash().iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
            if req_headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()) == Some(etag.as_str()) {
                return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response();
            }
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [(header::CONTENT_TYPE, mime.to_string()), (header::CACHE_CONTROL, "no-cache".to_string()), (header::ETAG, etag)],
                f.data.into_owned(),
            )
                .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn asset(Path(p): Path<String>, headers: HeaderMap) -> Response {
    serve_asset(&p, &headers)
}

async fn mcp_post(State(app): State<App>, body: Bytes) -> Response {
    if !app.auth.has_token() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let v: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => return Json(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })).into_response(),
    };
    let store = app.store.clone();
    match tokio::task::spawn_blocking(move || mcp::handle(&store, v)).await {
        Ok(Some(r)) => Json(r).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
