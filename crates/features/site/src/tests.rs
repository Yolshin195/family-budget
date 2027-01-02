//! Тесты фичи «Сайт»: воронка без персональных данных, полнота переводов лендинга.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use kernel::auth::CONSENT_VERSION;
use kernel::error::AppResult;
use kernel::i18n::Lang;

use crate::documents::{Kind, field};
use crate::ports::{Deps, FunnelSource};
use crate::service::SiteService;

struct FakeFunnel;

#[async_trait]
impl FunnelSource for FakeFunnel {
    async fn signups(&self, from: DateTime<Utc>, _to: DateTime<Utc>) -> AppResult<i64> {
        Ok(if from.date_naive() == NaiveDate::from_ymd_opt(2026, 10, 13).unwrap() { 3 } else { 0 })
    }
    async fn first_expenses(&self, _from: DateTime<Utc>, _to: DateTime<Utc>) -> AppResult<i64> {
        Ok(1)
    }
}

#[tokio::test]
async fn funnel_counts_visits_signups_and_first_expense() {
    let svc = SiteService::new(Deps { funnel: Arc::new(FakeFunnel) });
    let day = NaiveDate::from_ymd_opt(2026, 10, 13).unwrap();
    for _ in 0..10 {
        svc.visit_on(day);
    }
    svc.visit_on(day.pred_opt().unwrap());
    let f = svc.funnel(day).await.unwrap();
    assert_eq!((f.visits, f.signups, f.first_expenses), (10, 3, 1));
}

#[test]
fn templates_are_translated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let missing =
        kernel::i18n::missing_keys(&[root.join("templates"), root.join("src/adapters")], Some(crate::i18n::dict));
    assert!(missing.is_empty(), "нет перевода для ключей: {missing:?}");
}

#[test]
fn legal_pages_have_all_sections_in_every_language() {
    for kind in ["terms", "deletion"] {
        for key in ["title", "intro", "h1", "p1", "h2", "p2", "h3", "p3", "h4", "p4"] {
            let (ru, en, th) = crate::i18n::dict(&format!("{kind}.{key}")).unwrap_or_else(|| panic!("{kind}.{key}"));
            assert!(!ru.is_empty() && !en.is_empty() && !th.is_empty(), "{kind}.{key}");
        }
    }
}

/// Ключи лендинга, которые шаблон собирает через `format!` (их не видит `templates_are_translated`), и
/// остальные тексты первого экрана: все на трёх языках и без «бесплатно», пока не решена монетизация (ТЗ, раздел 11).
#[test]
fn landing_texts_are_complete_and_promise_nothing_free() {
    let mut keys: Vec<String> =
        ["meta.description", "hero.badge", "hero.title", "hero.subtitle", "ai.lead", "demo.text", "final.text"]
            .map(String::from)
            .to_vec();
    let cards = (1..=9).map(|n| format!("b{n}")).chain((1..=4).map(|n| format!("ai{n}")));
    let cards = cards
        .chain((1..=3).map(|n| format!("trust{n}")))
        .chain((1..=3).map(|n| format!("s{n}")))
        .chain((1..=4).map(|n| format!("sec{n}")));
    for c in cards {
        keys.push(format!("{c}.title"));
        keys.push(format!("{c}.text"));
    }
    keys.extend((1..=7).flat_map(|n| [format!("q{n}"), format!("a{n}")]));
    keys.extend((1..=3).flat_map(|n| [format!("chat.l{n}"), format!("chat.s{n}")]));
    for key in &keys {
        let (ru, en, th) = crate::i18n::dict(key).unwrap_or_else(|| panic!("нет ключа {key}"));
        assert!(!ru.is_empty() && !en.is_empty() && !th.is_empty(), "{key}");
        assert!(
            !ru.to_lowercase().contains("бесплат") && !en.to_lowercase().contains("free") && !th.contains("ฟรี"),
            "{key}"
        );
    }
}

/// Политика и согласие на трёх языках: заголовок, дата, разделы; ссылки ведут на страницы приложения, сырого
/// Markdown и адресов Zola в HTML нет.
#[test]
fn documents_render_in_every_language() {
    for kind in [Kind::Privacy, Kind::Consent] {
        for lang in Lang::ALL {
            let d = kind.load(lang);
            assert!(!d.title.is_empty() && !d.description.is_empty(), "{kind:?} {lang:?}");
            assert!(d.updated >= NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(), "{kind:?} {lang:?}: дата");
            assert!(d.html.matches("<h2>").count() >= 8, "{kind:?} {lang:?}: разделы");
            assert!(!d.html.contains("@/") && !d.html.contains("**") && !d.html.contains("](/"), "{kind:?} {lang:?}");
            let other = if kind == Kind::Privacy { "consent" } else { "privacy" };
            assert!(d.html.contains(&format!("href=\"/{other}?lang={}\"", lang.code())), "{kind:?} {lang:?}: ссылка");
        }
    }
}

/// Сохранённая у пользователя версия указывает на точный текст. Текст согласия изменился — новая версия: дата в
/// `extra.version`, в последнем разделе на трёх языках и в `kernel::auth::CONSENT_VERSION`; приложение спросит
/// согласие у всех заново. Опечатка или заполненное место до первой выкладки — только новая сумма здесь.
#[test]
fn consent_text_matches_its_version() {
    const SHA256: [&str; 3] = [
        "25b1158e6fdb4dee064fa9f7a0ba28cf1d0a1957cb5eafcc3c33c0cfbf660326",
        "ad25977338c734c77ef4f8b97baf9d82abef6f4321a667a6c25a8b95fb7d0593",
        "ebb2c7b1d6b281ac89cba753c84b3fcf88d5ada479b395cc336a2b3d29a45f35",
    ];
    for (lang, sha) in Lang::ALL.into_iter().zip(SHA256) {
        let source = Kind::Consent.source(lang);
        assert_eq!(field(source, "version"), Some(CONSENT_VERSION), "{lang:?}: extra.version");
        assert!(Kind::Consent.load(lang).html.contains(CONSENT_VERSION), "{lang:?}: версия в тексте");
        assert_eq!(kernel::crypto::sha256_hex(source), sha, "{lang:?}: текст согласия изменился");
    }
}

#[tokio::test]
async fn consent_and_privacy_pages_are_public() {
    use axum::body::{Body, to_bytes};
    use tower::ServiceExt;

    let svc = Arc::new(SiteService::new(Deps { funnel: Arc::new(FakeFunnel) }));
    let app = crate::adapters::web::public(svc, Arc::new(kernel::config::Config::test()));
    for (uri, text) in [
        ("/consent", "Согласие на обработку персональных данных"),
        ("/consent?lang=en", "Consent to the processing of personal data"),
        ("/privacy", "152-ФЗ"),
        ("/privacy?lang=th", "152-FZ"),
    ] {
        let req = axum::http::Request::builder().uri(uri).body(Body::empty()).unwrap();
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), axum::http::StatusCode::OK, "{uri}");
        let html = String::from_utf8(to_bytes(resp.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap();
        assert!(html.contains(text) && html.contains("/consent?lang="), "{uri}");
        assert!(html.contains("<mark>") || !html.contains("&lt;mark"), "{uri}: HTML экранирован");
    }
}
