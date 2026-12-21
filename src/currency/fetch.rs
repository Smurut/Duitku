//! Pengambilan kurs dari API gratis tanpa API key (Frankfurter, sumber data bank sentral).
//!
//! Hanya kode mata uang yang dikirim ke server; tidak ada data pengguna. Pengambilan berjalan
//! di thread terpisah sehingga UI tidak pernah menunggu jaringan.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;

use super::{Currency, RateTable};

pub const SOURCE_NAME: &str = "Frankfurter";
/// Variabel lingkungan untuk mengganti alamat API (pengujian lokal).
pub const URL_ENV: &str = "DUITKU_RATES_URL";

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailKind {
    /// Tidak ada koneksi, timeout, atau server tidak terjangkau.
    Network,
    /// Server menjawab tetapi isinya tidak bisa dipakai.
    BadResponse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchError {
    pub kind: FailKind,
    /// Detail teknis (bahasa Inggris), hanya untuk diagnosis.
    pub detail: String,
}

impl FetchError {
    fn network(detail: impl ToString) -> Self {
        Self {
            kind: FailKind::Network,
            detail: detail.to_string(),
        }
    }

    fn bad(detail: impl ToString) -> Self {
        Self {
            kind: FailKind::BadResponse,
            detail: detail.to_string(),
        }
    }
}

/// Sumber kurs. Dipisah dari HTTP agar bisa diganti saat pengujian.
pub trait RateSource: Send + Sync {
    fn fetch(&self) -> Result<RateTable, FetchError>;
}

pub struct HttpSource {
    urls: Vec<String>,
}

impl HttpSource {
    pub fn new(urls: Vec<String>) -> Self {
        Self { urls }
    }

    /// Alamat bawaan, atau satu alamat dari `DUITKU_RATES_URL` bila diatur.
    pub fn from_env() -> Self {
        if let Ok(url) = std::env::var(URL_ENV) {
            if !url.trim().is_empty() {
                return Self::new(vec![url.trim().to_owned()]);
            }
        }
        let quotes = Currency::ALL
            .iter()
            .filter(|c| **c != Currency::Usd)
            .map(|c| c.code())
            .collect::<Vec<_>>()
            .join(",");
        Self::new(vec![
            format!("https://api.frankfurter.dev/v2/rates?base=USD&quotes={quotes}"),
            format!("https://api.frankfurter.dev/v1/latest?base=USD&symbols={quotes}"),
        ])
    }

    fn get(url: &str) -> Result<String, FetchError> {
        let agent = ureq::AgentBuilder::new()
            .timeout(TIMEOUT)
            .user_agent(concat!("DuitKu/", env!("CARGO_PKG_VERSION")))
            .build();
        match agent.get(url).call() {
            Ok(response) => {
                let mut body = String::new();
                response
                    .into_reader()
                    .take(MAX_BODY)
                    .read_to_string(&mut body)
                    .map_err(FetchError::network)?;
                Ok(body)
            }
            Err(ureq::Error::Status(code, _)) => Err(FetchError::bad(format!("HTTP {code}"))),
            Err(e) => Err(FetchError::network(e)),
        }
    }
}

impl RateSource for HttpSource {
    fn fetch(&self) -> Result<RateTable, FetchError> {
        let mut last = FetchError::bad("no URL configured");
        for url in &self.urls {
            match Self::get(url).and_then(|body| parse_rates(&body, Utc::now())) {
                Ok(table) => return Ok(table),
                // Tidak ada jaringan: mencoba alamat lain hanya membuang waktu.
                Err(e) if e.kind == FailKind::Network => return Err(e),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

type Entry = (Currency, Currency, f64, String);

/// Baris berbentuk `{"date","base","quote","rate"}`; baris yang tidak dikenal dilewati.
fn collect_rows(items: &[Value], entries: &mut Vec<Entry>) {
    for item in items {
        let (Some(base), Some(quote), Some(rate)) = (
            item.get("base")
                .and_then(Value::as_str)
                .and_then(Currency::from_code),
            item.get("quote")
                .and_then(Value::as_str)
                .and_then(Currency::from_code),
            item.get("rate").and_then(number),
        ) else {
            continue;
        };
        let date = item.get("date").and_then(Value::as_str).unwrap_or("");
        entries.push((base, quote, rate, date.to_owned()));
    }
}

/// Membaca respons Frankfurter. Menerima dua bentuk yang dipakai versinya:
/// `{"base":"USD","date":"...","rates":{"IDR":...}}` dan daftar
/// `[{"date":"...","base":"USD","quote":"IDR","rate":...}, ...]`.
/// Mata uang di luar daftar DuitKu diabaikan; semua mata uang DuitKu harus ada.
pub fn parse_rates(body: &str, now: DateTime<Utc>) -> Result<RateTable, FetchError> {
    let value: Value = serde_json::from_str(body).map_err(FetchError::bad)?;

    // (base, quote, rate, date)
    let mut entries: Vec<Entry> = Vec::new();
    match &value {
        Value::Array(items) => collect_rows(items, &mut entries),
        Value::Object(map) => match map.get("rates") {
            Some(Value::Object(rates)) => {
                let base = map
                    .get("base")
                    .and_then(Value::as_str)
                    .and_then(Currency::from_code)
                    .ok_or_else(|| FetchError::bad("unknown or missing base currency"))?;
                let date = map.get("date").and_then(Value::as_str).unwrap_or("");
                for (code, rate) in rates {
                    if let (Some(quote), Some(rate)) = (Currency::from_code(code), number(rate)) {
                        entries.push((base, quote, rate, date.to_owned()));
                    }
                }
            }
            Some(Value::Array(items)) => collect_rows(items, &mut entries),
            _ => collect_rows(std::slice::from_ref(&value), &mut entries),
        },
        _ => {}
    }

    let base = entries
        .first()
        .map(|e| e.0)
        .ok_or_else(|| FetchError::bad("no usable rates in response"))?;
    let mut rates = BTreeMap::from([(base, 1.0)]);
    let mut date = String::new();
    for (b, quote, rate, d) in &entries {
        if *b == base && *quote != base {
            rates.insert(*quote, *rate);
            if d.as_str() > date.as_str() {
                date = d.clone();
            }
        }
    }
    RateTable::new(base, rates, date, now, SOURCE_NAME.to_owned()).map_err(FetchError::bad)
}

/// Jalankan `source` di thread terpisah. Hasilnya diambil UI lewat `Receiver`;
/// UI digambar ulang begitu hasil siap.
pub fn spawn(
    source: Arc<dyn RateSource>,
    ctx: egui::Context,
) -> mpsc::Receiver<Result<RateTable, FetchError>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(source.fetch());
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
pub(crate) mod testing {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;

    /// Sumber palsu yang menjawab berurutan dari daftar.
    pub struct FakeSource(pub Mutex<VecDeque<Result<RateTable, FetchError>>>);

    impl FakeSource {
        pub fn new(answers: Vec<Result<RateTable, FetchError>>) -> Self {
            Self(Mutex::new(answers.into()))
        }
    }

    impl RateSource for FakeSource {
        fn fetch(&self) -> Result<RateTable, FetchError> {
            self.0
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err(FetchError::network("no more answers")))
        }
    }

    pub fn network_error() -> FetchError {
        FetchError::network("offline")
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    const V1: &str = r#"{"amount":1.0,"base":"USD","date":"2026-12-19",
        "rates":{"EUR":0.85,"GBP":0.74,"IDR":16800.5,"JPY":155.2,"SGD":1.29,"CHF":0.8}}"#;
    const LIST: &str = r#"[
        {"date":"2026-12-19","base":"USD","quote":"IDR","rate":16800.5},
        {"date":"2026-12-19","base":"USD","quote":"EUR","rate":0.85},
        {"date":"2026-12-19","base":"USD","quote":"GBP","rate":0.74},
        {"date":"2026-12-19","base":"USD","quote":"JPY","rate":155.2},
        {"date":"2026-12-18","base":"USD","quote":"SGD","rate":"1.29"}]"#;

    fn now() -> DateTime<Utc> {
        "2026-12-20T03:00:00Z".parse().unwrap()
    }

    #[test]
    fn parses_object_shape_and_ignores_unknown_currencies() {
        let t = parse_rates(V1, now()).unwrap();
        assert_eq!(t.base, Currency::Usd);
        assert_eq!(t.rates[&Currency::Idr], 16800.5);
        assert_eq!(t.rates[&Currency::Usd], 1.0);
        assert_eq!(t.rate_date, "2026-12-19");
        assert_eq!(t.fetched_at, now());
        assert_eq!(t.source, SOURCE_NAME);
        assert_eq!(t.rates.len(), 6);
    }

    #[test]
    fn parses_list_shape_with_string_rates() {
        let t = parse_rates(LIST, now()).unwrap();
        assert_eq!(t.rates[&Currency::Sgd], 1.29);
        assert_eq!(t.rate_date, "2026-12-19");
        let wrapped = format!(r#"{{"rates":{LIST}}}"#);
        assert_eq!(parse_rates(&wrapped, now()).unwrap(), t);
    }

    #[test]
    fn accepts_another_base_currency() {
        let eur = r#"{"base":"EUR","date":"2026-12-19","rates":
            {"USD":1.18,"GBP":0.87,"IDR":19800,"JPY":183,"SGD":1.52}}"#;
        let t = parse_rates(eur, now()).unwrap();
        assert_eq!(t.base, Currency::Eur);
        assert_eq!(t.rates[&Currency::Eur], 1.0);
        assert!(t.convert(100, Currency::Eur, Currency::Usd).is_some());
    }

    #[test]
    fn rejects_unusable_responses() {
        let missing_jpy =
            r#"{"base":"USD","rates":{"EUR":0.85,"GBP":0.74,"IDR":16800,"SGD":1.29}}"#;
        let zero =
            r#"{"base":"USD","rates":{"EUR":0,"GBP":0.74,"IDR":16800,"JPY":155,"SGD":1.29}}"#;
        let negative =
            r#"{"base":"USD","rates":{"EUR":-1,"GBP":0.74,"IDR":16800,"JPY":155,"SGD":1.29}}"#;
        for bad in [
            "",
            "not json",
            "[]",
            "{}",
            r#"{"message":"rate limited"}"#,
            r#"{"base":"CHF","rates":{"USD":1.1}}"#,
            missing_jpy,
            zero,
            negative,
        ] {
            let err = parse_rates(bad, now()).unwrap_err();
            assert_eq!(err.kind, FailKind::BadResponse, "{bad}");
        }
    }

    /// Server HTTP kecil di localhost yang menjawab satu permintaan per entri.
    fn serve(responses: Vec<(u16, &'static str)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (status, body) in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        url
    }

    #[test]
    fn http_source_reads_rates_from_a_server() {
        let url = serve(vec![(200, V1)]);
        let table = HttpSource::new(vec![url]).fetch().unwrap();
        assert_eq!(table.rates[&Currency::Jpy], 155.2);
    }

    #[test]
    fn http_source_falls_back_to_next_url_on_server_error() {
        let a = serve(vec![(404, "nope")]);
        let b = serve(vec![(200, V1)]);
        let table = HttpSource::new(vec![a, b]).fetch().unwrap();
        assert_eq!(table.rates[&Currency::Eur], 0.85);
    }

    #[test]
    fn http_source_reports_bad_responses_and_server_errors() {
        let url = serve(vec![(500, "boom")]);
        let err = HttpSource::new(vec![url]).fetch().unwrap_err();
        assert_eq!(err, FetchError::bad("HTTP 500"));
        let url = serve(vec![(200, r#"{"base":"USD","rates":{"EUR":1}}"#)]);
        assert_eq!(
            HttpSource::new(vec![url]).fetch().unwrap_err().kind,
            FailKind::BadResponse
        );
    }

    #[test]
    fn http_source_reports_network_failure_without_trying_other_urls() {
        // Port yang baru saja dilepas: tidak ada yang mendengarkan.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let dead = format!("http://127.0.0.1:{port}");
        let alive = serve(vec![(200, V1)]);
        let err = HttpSource::new(vec![dead, alive]).fetch().unwrap_err();
        assert_eq!(err.kind, FailKind::Network);
    }
}
