//! Политика конфиденциальности и согласие на обработку персональных данных. Тексты — в `site/content` (Markdown с
//! заголовком TOML): их показывают и сайт (Zola), и приложение, второй копии нет.
//!
//! Сведений о владельце и подрядчиках в текстах нет — только места `<mark data-var="ИМЯ">[ЗАПОЛНИТЬ: …]</mark>`. Значения
//! берутся из переменных окружения ([`VARS`], .env.example); для сайта то же делает scripts/fill_legal.py.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use kernel::i18n::Lang;
use pulldown_cmark::{CowStr, Event, Parser, Tag, html};

/// Переменные правовых страниц. Для перевода — то же имя с `_EN` или `_TH`.
pub const VARS: [&str; 8] = [
    "LEGAL_OPERATOR_NAME",
    "LEGAL_OPERATOR_ADDRESS",
    "CONTACT_EMAIL",
    "LEGAL_HOSTING",
    "LEGAL_SERVER_LOCATION",
    "LEGAL_EMAIL_SERVICE",
    "LEGAL_BACKUP_LOCATION",
    "LEGAL_MAIL_RETENTION",
];

/// Не заданы — на страницах вместо них «[ЗАПОЛНИТЬ: …]».
pub fn missing(vars: &BTreeMap<String, String>) -> Vec<&'static str> {
    VARS.into_iter().filter(|n| !vars.contains_key(*n)).collect()
}

/// Подставить значения вместо `<mark data-var="…">…</mark>`; без значения место остаётся заметным.
fn fill(html: &str, lang: Lang, vars: &BTreeMap<String, String>) -> String {
    const OPEN: &str = "<mark data-var=\"";
    const CLOSE: &str = "</mark>";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        let (before, tail) = rest.split_at(at);
        out.push_str(before);
        let end = tail.find(CLOSE).map_or(tail.len(), |i| i + CLOSE.len());
        let name = tail[OPEN.len()..end].split('"').next().unwrap_or_default();
        match vars.get(&format!("{name}_{}", lang.upper())).or_else(|| vars.get(name)) {
            Some(v) => out.push_str(&escape(v)),
            None => out.push_str(&tail[..end]),
        }
        rest = &tail[end..];
    }
    out + rest
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Privacy,
    Consent,
}

/// Готовая страница.
pub struct Document {
    pub title: String,
    pub description: String,
    pub updated: NaiveDate,
    pub html: String,
}

impl Kind {
    pub fn source(self, lang: Lang) -> &'static str {
        macro_rules! content {
            ($file:literal) => {
                include_str!(concat!("../../../../site/content/", $file))
            };
        }
        match (self, lang) {
            (Kind::Privacy, Lang::Ru) => content!("privacy.md"),
            (Kind::Privacy, Lang::En) => content!("privacy.en.md"),
            (Kind::Privacy, Lang::Th) => content!("privacy.th.md"),
            (Kind::Consent, Lang::Ru) => content!("consent.md"),
            (Kind::Consent, Lang::En) => content!("consent.en.md"),
            (Kind::Consent, Lang::Th) => content!("consent.th.md"),
        }
    }

    pub fn load(self, lang: Lang, vars: &BTreeMap<String, String>) -> Document {
        let (head, body) = split(self.source(lang));
        let events = Parser::new(body).map(|e| match e {
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                let dest_url = page_link(&dest_url, lang).map(CowStr::from).unwrap_or(dest_url);
                Event::Start(Tag::Link { link_type, dest_url, title, id })
            }
            e => e,
        });
        let mut out = String::new();
        html::push_html(&mut out, events);
        Document {
            title: field(head, "title").unwrap_or_default().into(),
            description: field(head, "description").unwrap_or_default().into(),
            updated: field(head, "updated").and_then(|d| d.parse().ok()).unwrap_or_default(),
            html: fill(&out, lang, vars),
        }
    }
}

/// Заголовок `+++ … +++` и текст.
fn split(source: &str) -> (&str, &str) {
    source.strip_prefix("+++\n").and_then(|s| s.split_once("\n+++\n")).unwrap_or(("", source))
}

/// Значение строки `key = …` без кавычек: заголовки этих страниц — простые пары, разбор TOML не нужен.
pub fn field<'a>(head: &'a str, key: &str) -> Option<&'a str> {
    head.lines().find_map(|l| Some(l.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim().trim_matches('"')))
}

/// Ссылка Zola `@/consent.en.md` → адрес страницы приложения `/consent?lang=en`.
fn page_link(url: &str, lang: Lang) -> Option<String> {
    let page = url.strip_prefix("@/")?.split('.').next()?;
    Some(format!("/{page}?lang={}", lang.code()))
}
