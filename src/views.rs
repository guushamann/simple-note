//! HTML views (maud).

use crate::{checklist, md, store::{Doc, Kind}};
use maud::{html, Markup, PreEscaped, DOCTYPE};

pub struct Side {
    pub cats: Vec<(String, usize)>,
    pub active: Option<String>,
}

pub fn date(s: &str) -> &str {
    s.get(..10).unwrap_or(s)
}

pub fn page(title: &str, side: &Side, content: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " · simple-note" }
                link rel="stylesheet" href="/assets/style.css";
                link rel="manifest" href="/manifest.json";
                link rel="icon" href="/assets/icon.svg";
                script src="/assets/boot.js" {}
            }
            body {
                div.shell {
                    nav.side {
                        a.brand href="/" { "▤ simple-note" }
                        form.search action="/search" method="get" {
                            input type="search" name="q" placeholder="Search…" aria-label="Search";
                        }
                        details.newbox {
                            summary { "Add" }
                            (new_form(Kind::Note, "New note"))
                            (new_form(Kind::Checklist, "New checklist"))
                        }
                        div.cats {
                            a.cat.all.active[side.active.is_none()] href="/" { "All" }
                            @for (c, n) in &side.cats {
                                a.cat.active[side.active.as_deref() == Some(c.as_str())] href={"/?cat=" (md::enc(c))} { (c) " " span.n { (n) } }
                            }
                        }
                        div.sidefoot {
                            select #theme aria-label="Theme" {
                                option value="auto" { "Theme: auto" }
                                option value="light" { "Light" }
                                option value="dark" { "Dark" }
                                option value="nord" { "Nord" }
                                option value="dracula" { "Dracula" }
                                option value="solarized" { "Solarized" }
                            }
                            form method="post" action="/logout" { button.link type="submit" { "Log out" } }
                        }
                    }
                    main { (content) }
                }
                script src="/assets/htmx.min.js" {}
                script src="/assets/app.js" {}
            }
        }
    }
}

fn new_form(kind: Kind, label: &str) -> Markup {
    let k = if kind == Kind::Note { "note" } else { "checklist" };
    html! {
        form.newform method="post" action="/new" {
            input type="hidden" name="kind" value=(k);
            input type="text" name="title" placeholder=(label) required;
            input type="text" name="category" placeholder="category (optional)";
            button type="submit" { "Create" }
        }
    }
}

pub fn login(error: Option<&str>) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Sign in · simple-note" }
                link rel="stylesheet" href="/assets/style.css";
                link rel="manifest" href="/manifest.json";
                script src="/assets/boot.js" {}
            }
            body.loginbody {
                form.login method="post" action="/login" {
                    h1 { "▤ simple-note" }
                    @if let Some(e) = error { p.error { (e) } }
                    input type="text" name="user" placeholder="Username" autocomplete="username" required autofocus;
                    input type="password" name="password" placeholder="Password" autocomplete="current-password" required;
                    button type="submit" { "Sign in" }
                }
            }
        }
    }
}

fn row(d: &Doc) -> Markup {
    let prog = (d.kind == Kind::Checklist).then(|| checklist::progress(&checklist::parse(&d.body)));
    html! {
        li {
            a href=(d.url()) { (d.title) }
            @if let Some(c) = d.category() { span.chip { (c) } }
            @for t in &d.tags { span.chip.tag { "#" (t) } }
            span.grow {}
            @if let Some((done, total)) = prog {
                span.muted { (done) "/" (total) }
                @if total > 0 { progress.mini max=(total) value=(done) {} }
            }
            span.muted { (date(&d.updated)) }
        }
    }
}

pub fn doc_list(heading: &str, docs: &[Doc]) -> Markup {
    html! {
        section {
            h2 { (heading) " " span.n { (docs.len()) } }
            @if docs.is_empty() { p.muted { "Nothing here yet." } }
            ul.docs { @for d in docs { (row(d)) } }
        }
    }
}

pub fn home(cat: Option<&str>, notes: &[Doc], lists: &[Doc]) -> Markup {
    html! {
        h1 { @if let Some(c) = cat { (c) } @else { "Everything" } }
        (doc_list("Checklists", lists))
        (doc_list("Notes", notes))
    }
}

pub fn search(q: &str, hits: &[(Doc, String)]) -> Markup {
    html! {
        h1 { "Search" }
        form.search.big action="/search" method="get" { input type="search" name="q" value=(q) autofocus; }
        @if !q.trim().is_empty() && hits.is_empty() { p.muted { "No results for “" (q) "”." } }
        ul.docs.results {
            @for (d, snip) in hits {
                li { a href=(d.url()) { (d.title) } span.chip { (if d.kind == Kind::Note { "note" } else { "checklist" }) }
                    @if !snip.is_empty() { div.snip { (snip) } } }
            }
        }
    }
}

fn delete_form(d: &Doc) -> Markup {
    let k = if d.kind == Kind::Note { "note" } else { "checklist" };
    html! {
        form.inline method="post" action="/delete" data-confirm={"Delete “" (d.title) "”?"} {
            input type="hidden" name="kind" value=(k);
            input type="hidden" name="id" value=(d.id);
            button.danger type="submit" { "Delete" }
        }
    }
}

pub fn note_view(d: &Doc, rendered: &str, backlinks: &[Doc]) -> Markup {
    html! {
        article.note {
            header.dochead {
                h1 { (d.title) }
                div.actions {
                    a.btn href={"/note/edit?id=" (md::enc(&d.id))} { "Edit" }
                    (delete_form(d))
                }
            }
            p.meta {
                @if let Some(c) = d.category() { span.chip { (c) } }
                @for t in &d.tags { span.chip.tag { "#" (t) } }
                span.muted { "Updated " (date(&d.updated)) }
            }
            div.prose { (PreEscaped(rendered)) }
            @if rendered.contains("language-mermaid") {
                script src="/assets/mermaid.min.js" {}
                script src="/assets/diagrams.js" {}
            }
            @if !backlinks.is_empty() {
                section.backlinks {
                    h2 { "Linked from" }
                    ul { @for b in backlinks { li { a href=(b.url()) { (b.title) } } } }
                }
            }
        }
    }
}

pub fn note_edit(d: &Doc) -> Markup {
    let data = serde_json::json!({ "id": d.id, "markdown": d.body, "tags": d.tags.join(", ") });
    let data = serde_json::to_string(&data).unwrap().replace('<', "\\u003c");
    html! {
        div.edithead {
            input #title.titleinput type="text" value=(d.title) placeholder="Title" aria-label="Title";
            input #tags.tagsinput type="text" value=(d.tags.join(", ")) placeholder="tags, comma separated" aria-label="Tags";
            span #status.status { "Saved" }
            a.btn href=(d.url()) { "Done" }
        }
        div #editor {}
        section #diagram-preview.diagram-preview hidden { h2 { "Diagram preview" } }
        script #note-data type="application/json" { (PreEscaped(data)) }
        script src="/assets/mermaid.min.js" {}
        script src="/assets/diagrams.js" {}
        script src="/assets/editor.js" {}
        script src="/assets/edit.js" {}
    }
}

pub fn checklist_fragment(d: &Doc) -> Markup {
    let items = checklist::parse(&d.body);
    let (done, total) = checklist::progress(&items);
    let vals = |extra: &str| format!("{{\"id\":{},{}}}", serde_json::to_string(&d.id).unwrap(), extra);
    html! {
        div #cl data-id=(d.id) {
            @if total > 0 {
                div.prog { progress max=(total) value=(done) {} span.muted { (done) " / " (total) } }
            }
            ul.items {
                @for it in &items {
                    li.item.done[it.done] data-idx=(it.idx) style={"margin-left:" (it.indent * 24) "px"} {
                        span.handle title="Drag to reorder" { "⠿" }
                        button.check type="button" aria-label=(if it.done { "Mark not done" } else { "Mark done" })
                            hx-post="/list/toggle" hx-vals=(vals(&format!("\"idx\":{}", it.idx))) hx-target="#cl" hx-swap="outerHTML" {
                            span.circle {}
                        }
                        input.text type="text" name="text" value=(it.text) aria-label="Item text"
                            hx-post="/list/edit" hx-trigger="change" hx-vals=(vals(&format!("\"idx\":{}", it.idx))) hx-target="#cl" hx-swap="outerHTML";
                        button.mini.rowact type="button" title="Outdent" hx-post="/list/indent" hx-vals=(vals(&format!("\"idx\":{},\"delta\":-1", it.idx))) hx-target="#cl" hx-swap="outerHTML" { "←" }
                        button.mini.rowact type="button" title="Indent" hx-post="/list/indent" hx-vals=(vals(&format!("\"idx\":{},\"delta\":1", it.idx))) hx-target="#cl" hx-swap="outerHTML" { "→" }
                        button.mini.rowact.danger type="button" title="Remove" hx-post="/list/remove" hx-vals=(vals(&format!("\"idx\":{}", it.idx))) hx-target="#cl" hx-swap="outerHTML" { "✕" }
                    }
                }
            }
            form.additem hx-post="/list/add" hx-target="#cl" hx-swap="outerHTML" {
                input type="hidden" name="id" value=(d.id);
                input type="text" name="text" placeholder="Task name" autocomplete="off" aria-label="New item" autofocus;
                button type="submit" { "Add task" }
            }
        }
    }
}

pub fn checklist_view(d: &Doc) -> Markup {
    html! {
        header.dochead {
            input.titleinput type="text" value=(d.title) aria-label="Title" name="title"
                hx-post="/rename" hx-trigger="change" hx-swap="none" hx-vals={"{\"id\":" (serde_json::to_string(&d.id).unwrap()) ",\"kind\":\"checklist\"}"};
            div.actions { (delete_form(d)) }
        }
        p.meta {
            @if let Some(c) = d.category() { span.chip { (c) } }
            span.muted { "Updated " (date(&d.updated)) }
        }
        (checklist_fragment(d))
    }
}

pub fn wiki_missing(target: &str) -> Markup {
    html! {
        h1 { "No note called “" (target) "”" }
        form method="post" action="/new" {
            input type="hidden" name="kind" value="note";
            input type="hidden" name="title" value=(target);
            button type="submit" { "Create it" }
        }
    }
}

