//! Stocker for OpenIDEA: a watchlist quote panel for A-shares, Hong Kong,
//! US stocks and crypto. The web view (`plugin/web/index.html`) renders the
//! table and exchanges JSON messages with this module; quotes, search and
//! persistence go through the OpenIDEA host functions.

use std::collections::{BTreeMap, BTreeSet};

use openidea_plugin::host;
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{register_plugin, Context, Error, HttpRequest, Invocation, LogLevel, Plugin};
use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const VIEW_ID: &str = "stocker";
const STATE_KEY: &str = "stocker.state.v1";

const COLUMNS: &[&str] = &[
    "code", "name", "price", "change", "percent", "open", "prevClose", "high", "low", "volume",
    "amount", "cost", "qty", "marketValue", "profit", "dailyProfit", "updatedAt",
];

const SINA_QUOTE_HOST: &str = "https://hq.sinajs.cn/list=";
const SINA_SUGGEST_HOST: &str = "https://suggest3.sinajs.cn/suggest/type=&key=";
const TENCENT_QUOTE_HOST: &str = "https://qt.gtimg.cn/q=";
const TENCENT_SUGGEST_HOST: &str = "https://smartbox.gtimg.cn/s3/?v=2&t=all&c=1&q=";

const MAX_SYMBOLS_PER_REQUEST: usize = 40;

/// The four A-share benchmarks shown in the compact strip at the bottom,
/// independent of the watchlist. `(symbol, Chinese name, English name)`.
const INDEX_SYMBOLS: [(&str, &str, &str); 4] = [
    ("sh000001", "上证指数", "Shanghai Composite"),
    ("sz399001", "深证成指", "Shenzhen Component"),
    ("sz399006", "创业板指", "ChiNext"),
    ("sh000680", "科创综指", "STAR Composite"),
];

// ---------------------------------------------------------------------------
// state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Position {
    #[serde(default)]
    cost: f64,
    #[serde(default)]
    qty: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Sort {
    column: String,
    #[serde(default)]
    desc: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct WatchEntry {
    symbol: String,
    #[serde(default)]
    market: String,
    #[serde(default, rename = "customName")]
    custom_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct State {
    #[serde(default = "default_provider")]
    provider: String,
    #[serde(default = "default_interval", rename = "intervalSec")]
    interval_sec: u32,
    #[serde(default = "default_color", rename = "colorPattern")]
    color_pattern: String,
    #[serde(default = "default_columns")]
    columns: Vec<String>,
    #[serde(default)]
    watchlist: Vec<WatchEntry>,
    #[serde(default)]
    positions: BTreeMap<String, Position>,
    #[serde(default)]
    sort: Option<Sort>,
    #[serde(default = "default_language")]
    language: String,
    #[serde(default, rename = "pinyinNames")]
    pinyin_names: bool,
    #[serde(default = "default_true", rename = "showIndices")]
    show_indices: bool,
    #[serde(default = "default_true", rename = "showIndexPoints")]
    show_index_points: bool,
}

fn default_true() -> bool {
    true
}

fn default_provider() -> String {
    "tencent".into()
}

fn default_interval() -> u32 {
    10
}

fn default_color() -> String {
    "redUp".into()
}

fn default_language() -> String {
    "zh".into()
}

fn default_columns() -> Vec<String> {
    ["code", "name", "price", "percent", "change"].iter().map(|s| s.to_string()).collect()
}

impl Default for State {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            interval_sec: default_interval(),
            color_pattern: default_color(),
            columns: default_columns(),
            watchlist: ["sh000001", "sz399001", "sz399006"]
                .iter()
                .map(|symbol| WatchEntry {
                    symbol: (*symbol).to_string(),
                    market: market_of(symbol).to_string(),
                    custom_name: None,
                })
                .collect(),
            positions: BTreeMap::new(),
            sort: None,
            language: default_language(),
            pinyin_names: false,
            show_indices: true,
            show_index_points: true,
        }
    }
}

fn sanitize(mut state: State) -> State {
    if state.provider != "sina" && state.provider != "tencent" {
        state.provider = default_provider();
    }
    state.interval_sec = state.interval_sec.clamp(1, 300);
    if state.color_pattern != "greenUp" && state.color_pattern != "redUp" && state.color_pattern != "none" {
        state.color_pattern = default_color();
    }
    if state.language != "en" && state.language != "zh" {
        state.language = default_language();
    }
    state.columns.retain(|c| COLUMNS.contains(&c.as_str()));
    if state.columns.is_empty() {
        state.columns = default_columns();
    }
    let mut seen = BTreeSet::new();
    state.watchlist.retain_mut(|entry| {
        entry.symbol = normalize_symbol(&entry.symbol);
        if entry.symbol.is_empty() || !seen.insert(entry.symbol.clone()) {
            return false;
        }
        if entry.market.is_empty() {
            entry.market = market_of(&entry.symbol).to_string();
        }
        true
    });
    if state.sort.as_ref().is_some_and(|s| s.column.is_empty()) {
        state.sort = None;
    }
    state
}

// ---------------------------------------------------------------------------
// symbols
// ---------------------------------------------------------------------------

fn market_of(symbol: &str) -> &'static str {
    if symbol.starts_with("sh") || symbol.starts_with("sz") || symbol.starts_with("bj") {
        "AShare"
    } else if symbol.starts_with("hk") {
        "HKStocks"
    } else if symbol.starts_with("gb_") {
        "USStocks"
    } else if symbol.starts_with("btc_") {
        "Crypto"
    } else {
        "AShare"
    }
}

fn normalize_symbol(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    let low = text.to_ascii_lowercase();
    if (low.starts_with("sh") || low.starts_with("sz") || low.starts_with("bj")) && low.len() >= 8 {
        return low;
    }
    if low.starts_with("hk") && low.len() >= 7 {
        return low;
    }
    if low.starts_with("gb_") && low.len() > 3 {
        return low;
    }
    if low.starts_with("btc_") && low.len() > 4 {
        return low;
    }
    if text.chars().all(|c| c.is_ascii_digit()) {
        return match text.len() {
            6 => a_share_symbol(text),
            5 => format!("hk{text}"),
            4 => format!("hk0{text}"),
            _ => String::new(),
        };
    }
    if text.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return format!("gb_{low}");
    }
    String::new()
}

fn a_share_symbol(code: &str) -> String {
    let sh = ["60", "68", "90", "50", "51", "58", "56", "11", "13"];
    let sz = ["00", "30", "20", "15", "16", "18", "39"];
    let bj = ["43", "83", "87", "88", "92", "82", "89"];
    if sh.iter().any(|p| code.starts_with(p)) {
        format!("sh{code}")
    } else if sz.iter().any(|p| code.starts_with(p)) {
        format!("sz{code}")
    } else if bj.iter().any(|p| code.starts_with(p)) {
        format!("bj{code}")
    } else {
        format!("sh{code}")
    }
}

fn tencent_symbol(symbol: &str) -> Option<String> {
    if let Some(rest) = symbol.strip_prefix("gb_") {
        return Some(format!("us{}", rest.to_ascii_uppercase()));
    }
    if symbol.starts_with("btc_") {
        return None;
    }
    Some(symbol.to_string())
}

fn to_pinyin_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() * 2);
    let mut converted = false;
    for (ch, pinyin) in name.chars().zip(name.to_pinyin()) {
        if let Some(pinyin) = pinyin {
            let plain = pinyin.plain();
            let mut chars = plain.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
            converted = true;
        } else {
            out.push(ch);
        }
    }
    if converted { out } else { name.to_string() }
}

fn display_code(symbol: &str) -> String {
    if let Some(rest) = symbol.strip_prefix("gb_") {
        rest.to_ascii_uppercase()
    } else if let Some(rest) = symbol.strip_prefix("btc_") {
        rest.to_ascii_uppercase()
    } else if let Some(rest) = symbol.strip_prefix("hk") {
        rest.to_string()
    } else if let Some(rest) = symbol.strip_prefix("sh").or_else(|| symbol.strip_prefix("sz")).or_else(|| symbol.strip_prefix("bj")) {
        rest.to_string()
    } else {
        symbol.to_ascii_uppercase()
    }
}

// ---------------------------------------------------------------------------
// quotes
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quote {
    symbol: String,
    code: String,
    market: String,
    name: String,
    price: Option<f64>,
    change: Option<f64>,
    percent: Option<f64>,
    open: Option<f64>,
    prev_close: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    volume: Option<f64>,
    amount: Option<f64>,
    updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    symbol: String,
    code: String,
    market: String,
    name: String,
    pinyin_name: String,
    price: Option<f64>,
    change: Option<f64>,
    percent: Option<f64>,
    open: Option<f64>,
    prev_close: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    volume: Option<f64>,
    amount: Option<f64>,
    updated_at: String,
    custom_name: Option<String>,
}

#[derive(Serialize)]
struct SuggestItem {
    symbol: String,
    code: String,
    name: String,
    market: String,
}

fn round4(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

fn make_quote(
    symbol: &str,
    name: &str,
    price: f64,
    prev_close: f64,
    open: f64,
    high: f64,
    low: f64,
    volume: f64,
    amount: f64,
    updated_at: &str,
) -> Quote {
    let change = if prev_close != 0.0 { price - prev_close } else { 0.0 };
    let percent = if prev_close != 0.0 { change / prev_close * 100.0 } else { 0.0 };
    Quote {
        symbol: symbol.to_string(),
        code: display_code(symbol),
        market: market_of(symbol).to_string(),
        name: name.to_string(),
        price: Some(round4(price)),
        change: Some(round4(change)),
        percent: Some(round4(percent)),
        open: Some(round4(open)),
        prev_close: Some(round4(prev_close)),
        high: Some(round4(high)),
        low: Some(round4(low)),
        volume: Some((volume * 100.0).round() / 100.0),
        amount: Some((amount * 100.0).round() / 100.0),
        updated_at: updated_at.to_string(),
    }
}

fn http_get(url: &str, referer: Option<&str>) -> Result<Vec<u8>, Error> {
    let mut request = HttpRequest::get(url).header("User-Agent", "Mozilla/5.0 Stocker/1.0");
    if let Some(referer) = referer {
        request = request.header("Referer", referer);
    }
    request.timeout_ms = Some(3500);
    let response = host::fetch(&request)?;
    if response.status >= 400 {
        return Err(Error::Failed(format!("HTTP {}", response.status)));
    }
    Ok(response.body)
}

fn decode_gbk(body: &[u8]) -> String {
    let (text, _, _) = encoding_rs::GBK.decode(body);
    text.into_owned()
}

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn num_at(fields: &[&str], index: usize) -> f64 {
    fields.get(index).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0)
}

fn str_at<'a>(fields: &'a [&str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn chunks<'a>(items: &'a [String], size: usize) -> std::slice::Chunks<'a, String> {
    items.chunks(size)
}

/// Outcome of one refresh: freshly fetched quotes plus anything that went wrong.
/// `missing` lists requested symbols that no provider returned, so the caller can
/// keep the cached value but flag it as stale instead of posting it as fresh.
struct FetchResult {
    quotes: BTreeMap<String, Quote>,
    error: Option<Error>,
    missing: Vec<String>,
}

fn has_usable_quotes(found: &BTreeMap<String, Quote>, requested: &[String]) -> bool {
    requested.iter().any(|symbol| found.contains_key(symbol))
}

fn fetch_with_fallback(
    symbols: &[String],
    primary_is_sina: bool,
    quotes: &mut BTreeMap<String, Quote>,
    last_error: &mut Option<Error>,
) {
    let attempts: [fn(&[String]) -> Result<BTreeMap<String, Quote>, Error>; 2] = if primary_is_sina {
        [fetch_sina, fetch_tencent]
    } else {
        [fetch_tencent, fetch_sina]
    };
    let mut failed: Option<Error> = None;
    for fetch in attempts {
        match fetch(symbols) {
            Ok(found) if has_usable_quotes(&found, symbols) => {
                quotes.extend(found);
                return;
            }
            // HTTP 200 with an empty body is a provider failure, not a successful update:
            // remember it and try the alternate source.
            Ok(_) => failed = Some(Error::Failed("no quote data returned".into())),
            Err(error) => failed = Some(error),
        }
    }
    *last_error = failed;
}

fn fetch_quotes(state: &State) -> FetchResult {
    let mut quotes = BTreeMap::new();
    let mut last_error: Option<Error> = None;
    // Always include the benchmark indices in the same batched request.
    let mut symbols = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in &state.watchlist {
        if seen.insert(entry.symbol.clone()) {
            symbols.push(entry.symbol.clone());
        }
    }
    for (symbol, _, _) in INDEX_SYMBOLS {
        if seen.insert(symbol.to_string()) {
            symbols.push(symbol.to_string());
        }
    }
    let crypto: Vec<String> = symbols.iter().filter(|s| s.as_str().starts_with("btc_")).cloned().collect();
    let normal: Vec<String> = symbols.iter().filter(|s| !s.as_str().starts_with("btc_")).cloned().collect();

    if !normal.is_empty() {
        fetch_with_fallback(&normal, state.provider == "sina", &mut quotes, &mut last_error);
    }
    if !crypto.is_empty() {
        match fetch_sina(&crypto) {
            Ok(found) if has_usable_quotes(&found, &crypto) => quotes.extend(found),
            Ok(_) => last_error = Some(Error::Failed("no quote data returned".into())),
            Err(error) => last_error = Some(error),
        }
    }
    if quotes.is_empty() && last_error.is_none() {
        last_error = Some(Error::Failed("no quote data returned".into()));
    }
    let missing = symbols.iter().filter(|symbol| !quotes.contains_key(*symbol)).cloned().collect();
    FetchResult { quotes, error: last_error, missing }
}

fn fetch_sina(symbols: &[String]) -> Result<BTreeMap<String, Quote>, Error> {
    let mut quotes = BTreeMap::new();
    for chunk in chunks(symbols, MAX_SYMBOLS_PER_REQUEST) {
        let url = format!("{SINA_QUOTE_HOST}{}", chunk.join(","));
        let body = http_get(&url, Some("https://finance.sina.com.cn"))?;
        quotes.extend(parse_sina(&decode_gbk(&body)));
    }
    Ok(quotes)
}

fn fetch_tencent(symbols: &[String]) -> Result<BTreeMap<String, Quote>, Error> {
    let mut quotes = BTreeMap::new();
    for chunk in chunks(symbols, MAX_SYMBOLS_PER_REQUEST) {
        let mapped: Vec<String> = chunk.iter().filter_map(|s| tencent_symbol(s)).collect();
        if mapped.is_empty() {
            continue;
        }
        let url = format!("{TENCENT_QUOTE_HOST}{}", mapped.join(","));
        let body = http_get(&url, None)?;
        quotes.extend(parse_tencent(&decode_gbk(&body)));
    }
    Ok(quotes)
}

fn parse_sina(text: &str) -> BTreeMap<String, Quote> {
    let mut out = BTreeMap::new();
    const PREFIX: &str = "var hq_str_";
    for line in text.lines() {
        let Some(marker) = line.find(PREFIX) else { continue };
        let Some(eq) = line[marker..].find('=').map(|i| marker + i) else { continue };
        let Some(quote_start) = line[eq..].find('"').map(|i| eq + i + 1) else { continue };
        let Some(quote_end) = line.rfind('"') else { continue };
        if quote_end <= quote_start {
            continue;
        }
        let symbol = line[marker + PREFIX.len()..eq].trim();
        let payload = &line[quote_start..quote_end];
        if payload.is_empty() {
            continue;
        }
        let mut fields: Vec<&str> = Vec::with_capacity(40);
        fields.push(symbol);
        fields.extend(payload.split(','));
        let market = market_of(symbol);
        let quote = match market {
            "AShare" => make_quote(
                symbol,
                str_at(&fields, 1),
                num_at(&fields, 4),
                num_at(&fields, 3),
                num_at(&fields, 2),
                num_at(&fields, 5),
                num_at(&fields, 6),
                num_at(&fields, 9),
                num_at(&fields, 10),
                &format!("{} {}", str_at(&fields, 31), str_at(&fields, 32)).trim(),
            ),
            "HKStocks" => make_quote(
                symbol,
                str_at(&fields, 2),
                num_at(&fields, 7),
                num_at(&fields, 4),
                num_at(&fields, 3),
                num_at(&fields, 5),
                num_at(&fields, 6),
                0.0,
                0.0,
                &format!("{} {}", str_at(&fields, 18), str_at(&fields, 19)).trim(),
            ),
            "USStocks" => make_quote(
                symbol,
                str_at(&fields, 1),
                num_at(&fields, 2),
                num_at(&fields, 27),
                num_at(&fields, 6),
                num_at(&fields, 7),
                num_at(&fields, 8),
                num_at(&fields, 11),
                0.0,
                str_at(&fields, 4).trim(),
            ),
            "Crypto" => {
                let price = num_at(&fields, 9);
                let opening = num_at(&fields, 6);
                make_quote(
                    symbol,
                    str_at(&fields, 10),
                    price,
                    opening,
                    opening,
                    num_at(&fields, 7),
                    num_at(&fields, 8),
                    0.0,
                    0.0,
                    &format!("{} {}", str_at(&fields, 12), str_at(&fields, 1)).trim(),
                )
            }
            _ => continue,
        };
        out.insert(symbol.to_string(), quote);
    }
    out
}

fn parse_tencent(text: &str) -> BTreeMap<String, Quote> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("v_") {
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        let key = &line[2..eq];
        let payload = &line[eq + 1..];
        let Some(start) = payload.find('"') else { continue };
        let Some(end) = payload.rfind('"') else { continue };
        if end <= start {
            continue;
        }
        let mut fields: Vec<&str> = Vec::with_capacity(80);
        fields.push(key);
        fields.extend(payload[start + 1..end].split('~'));
        if fields.len() < 36 {
            continue;
        }
        let symbol = if key.starts_with("sh") || key.starts_with("sz") || key.starts_with("bj") {
            key.to_string()
        } else if key.starts_with("hk") {
            key.to_string()
        } else if let Some(rest) = key.strip_prefix("us") {
            format!("gb_{}", rest.to_ascii_lowercase())
        } else {
            continue;
        };
        let market = market_of(&symbol);
        let mut volume = num_at(&fields, 7);
        let mut amount = num_at(&fields, 38);
        if market == "AShare" {
            volume *= 100.0;
            amount *= 10000.0;
        } else if market == "USStocks" {
            amount = 0.0;
        }
        let quote = make_quote(
            &symbol,
            str_at(&fields, 2),
            num_at(&fields, 4),
            num_at(&fields, 5),
            num_at(&fields, 6),
            num_at(&fields, 34),
            num_at(&fields, 35),
            volume,
            amount,
            &tencent_time(str_at(&fields, 31)),
        );
        out.insert(symbol, quote);
    }
    out
}

fn tencent_time(raw: &str) -> String {
    let text = raw.trim();
    if text.len() == 14 && text.chars().all(|c| c.is_ascii_digit()) {
        return format!(
            "{}-{}-{} {}:{}:{}",
            &text[0..4],
            &text[4..6],
            &text[6..8],
            &text[8..10],
            &text[10..12],
            &text[12..14]
        );
    }
    let normalized = text.replace('/', "-");
    if normalized.len() == 16 {
        return format!("{normalized}:00");
    }
    normalized
}

// ---------------------------------------------------------------------------
// search
// ---------------------------------------------------------------------------

fn looks_like_crypto(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    ["btc", "eth", "doge", "usdt"].iter().any(|p| lower.starts_with(p))
}

fn suggest(query: &str, provider: &str) -> Vec<SuggestItem> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    if provider == "sina" || looks_like_crypto(query) {
        let items = suggest_sina(query);
        if !items.is_empty() || provider == "sina" {
            return items;
        }
    }
    suggest_tencent(query)
}

fn suggest_sina(query: &str) -> Vec<SuggestItem> {
    let url = format!("{SINA_SUGGEST_HOST}{}", percent_encode(query));
    let Ok(body) = http_get(&url, Some("https://finance.sina.com.cn")) else { return Vec::new() };
    let text = decode_gbk(&body);
    let Some(start) = text.find('"') else { return Vec::new() };
    let Some(end) = text.rfind('"') else { return Vec::new() };
    if end <= start {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for item in text[start + 1..end].split(';') {
        let fields: Vec<&str> = item.split(',').collect();
        if fields.len() < 5 {
            continue;
        }
        let name = fields[0].trim();
        let kind = fields[1].trim();
        let code = fields[2].trim();
        let raw_symbol = fields[3].trim();
        let (market, symbol) = match kind {
            "11" | "81" => (
                "AShare",
                if raw_symbol.starts_with("sh") || raw_symbol.starts_with("sz") || raw_symbol.starts_with("bj") {
                    raw_symbol.to_ascii_lowercase()
                } else {
                    a_share_symbol(code)
                },
            ),
            "31" => {
                if code.len() == 5 && code.chars().all(|c| c.is_ascii_digit()) {
                    ("HKStocks", format!("hk{code}"))
                } else if raw_symbol.to_ascii_lowercase().starts_with("hk") {
                    ("HKStocks", raw_symbol.to_ascii_lowercase())
                } else {
                    continue;
                }
            }
            "41" => {
                let lower = raw_symbol.to_ascii_lowercase();
                ("USStocks", if lower.starts_with("gb_") { lower } else { format!("gb_{lower}") })
            }
            "71" => {
                let lower = raw_symbol.to_ascii_lowercase();
                ("Crypto", if lower.starts_with("btc_") { lower } else { format!("btc_{lower}") })
            }
            _ => continue,
        };
        if name.is_empty() || !seen.insert(symbol.clone()) {
            continue;
        }
        out.push(SuggestItem { symbol: symbol.clone(), code: display_code(&symbol), name: name.to_string(), market: market.to_string() });
        if out.len() >= 30 {
            break;
        }
    }
    out
}

fn suggest_tencent(query: &str) -> Vec<SuggestItem> {
    let url = format!("{TENCENT_SUGGEST_HOST}{}", percent_encode(query));
    let Ok(body) = http_get(&url, None) else { return Vec::new() };
    let text = decode_gbk(&body);
    let Some(start) = text.find('"') else { return Vec::new() };
    let Some(end) = text.rfind('"') else { return Vec::new() };
    if end <= start {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for item in text[start + 1..end].split('^') {
        let fields: Vec<&str> = item.split('~').collect();
        if fields.len() < 5 {
            continue;
        }
        let market_key = fields[0].trim().to_ascii_lowercase();
        let code = fields[1].trim();
        let name = unescape(fields[2].trim());
        let kind = fields[4].trim().to_ascii_uppercase();
        if name.is_empty() || code.is_empty() {
            continue;
        }
        if !(kind.starts_with("GP") || kind.starts_with("ZS")) {
            continue;
        }
        let (market, symbol) = match market_key.as_str() {
            "sh" | "sz" | "bj" => ("AShare", format!("{market_key}{code}")),
            "hk" => ("HKStocks", format!("hk{code}")),
            "us" => {
                let base = code.split('.').next().unwrap_or(code).to_ascii_uppercase();
                ("USStocks", format!("gb_{}", base.to_ascii_lowercase()))
            }
            _ => continue,
        };
        if !seen.insert(symbol.clone()) {
            continue;
        }
        out.push(SuggestItem { symbol: symbol.clone(), code: display_code(&symbol), name, market: market.to_string() });
        if out.len() >= 30 {
            break;
        }
    }
    out
}

fn unescape(text: &str) -> String {
    if !text.contains("\\u") {
        return text.to_string();
    }
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'u') {
            chars.next();
            let hex: String = chars.by_ref().take(4).collect();
            if let Ok(value) = u32::from_str_radix(&hex, 16) {
                if let Some(ch) = char::from_u32(value) {
                    out.push(ch);
                    continue;
                }
            }
            out.push_str("\\u");
            out.push_str(&hex);
        } else {
            out.push(c);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// plugin
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Stocker {
    quotes: BTreeMap<String, Quote>,
    pending_ui: Option<String>,
    language: String,
    refresh_count: u64,
}

impl Stocker {
    fn load_state(&self) -> State {
        match host::storage::get(STATE_KEY) {
            Ok(Some(raw)) => serde_json::from_str::<State>(&raw).map(sanitize).unwrap_or_default(),
            _ => State::default(),
        }
    }

    fn save_state(&self, state: &State) {
        match serde_json::to_string(state) {
            Ok(text) => {
                if let Err(error) = host::storage::set(STATE_KEY, &text) {
                    let message = self.tr("保存设置失败：", "Could not save settings: ").to_owned() + &error.to_string();
                    self.toast("error", &message);
                }
            }
            Err(error) => {
                let message = self.tr("保存设置失败：", "Could not save settings: ").to_owned() + &error.to_string();
                self.toast("error", &message);
            }
        }
    }

    fn post(&self, value: &Value) {
        if let Ok(text) = serde_json::to_string(value) {
            let _ = host::post_view_message(VIEW_ID, &text);
        }
    }

    fn toast(&self, level: &str, message: &str) {
        self.post(&json!({"type": "toast", "level": level, "message": message}));
    }

    fn tr(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.language == "en" { en } else { zh }
    }

    fn snapshot(&mut self, state: &State, refresh: bool, message: Option<&str>) {
        let mut error: Option<String> = None;
        if refresh {
            let fetched = fetch_quotes(state);
            self.quotes.extend(fetched.quotes);
            if let Some(failure) = fetched.error {
                error = Some(failure.to_string());
            } else if !fetched.missing.is_empty() {
                // Keep the cached values for these rows, but say they are stale.
                let message = self.tr("部分行情未更新：", "Some quotes did not update: ").to_owned()
                    + &fetched.missing.join(", ");
                error = Some(message);
            }
        }
        let mut rows: Vec<Row> = Vec::with_capacity(state.watchlist.len());
        for entry in &state.watchlist {
            let custom = entry.custom_name.clone();
            if let Some(quote) = self.quotes.get(&entry.symbol) {
                let mut row = Row {
                    symbol: quote.symbol.clone(),
                    code: quote.code.clone(),
                    market: quote.market.clone(),
                    name: custom.clone().unwrap_or_else(|| quote.name.clone()),
                    pinyin_name: to_pinyin_name(&quote.name),
                    price: quote.price,
                    change: quote.change,
                    percent: quote.percent,
                    open: quote.open,
                    prev_close: quote.prev_close,
                    high: quote.high,
                    low: quote.low,
                    volume: quote.volume,
                    amount: quote.amount,
                    updated_at: quote.updated_at.clone(),
                    custom_name: custom,
                };
                if row.market.is_empty() {
                    row.market = market_of(&entry.symbol).to_string();
                }
                rows.push(row);
            } else {
                rows.push(Row {
                    symbol: entry.symbol.clone(),
                    code: display_code(&entry.symbol),
                    market: entry.market.clone(),
                    name: custom.clone().unwrap_or_else(|| display_code(&entry.symbol)),
                    pinyin_name: to_pinyin_name(&custom.clone().unwrap_or_else(|| display_code(&entry.symbol))),
                    price: None,
                    change: None,
                    percent: None,
                    open: None,
                    prev_close: None,
                    high: None,
                    low: None,
                    volume: None,
                    amount: None,
                    updated_at: String::new(),
                    custom_name: custom,
                });
            }
        }
        if refresh {
            self.refresh_count = self.refresh_count.wrapping_add(1);
            if self.refresh_count == 1 || self.refresh_count % 600 == 0 {
                host::log(
                    LogLevel::Info,
                    &format!(
                        "stocker: refresh #{} rows={} error={}",
                        self.refresh_count,
                        rows.len(),
                        error.as_deref().unwrap_or("")
                    ),
                );
            }
        }
        let indices: Vec<Value> = INDEX_SYMBOLS
            .iter()
            .map(|(symbol, name_zh, name_en)| {
                let quote = self.quotes.get(*symbol);
                json!({
                    "symbol": symbol,
                    "name": if state.language == "en" { *name_en } else { *name_zh },
                    "price": quote.and_then(|q| q.price),
                    "change": quote.and_then(|q| q.change),
                    "percent": quote.and_then(|q| q.percent),
                    "updatedAt": quote.map(|q| q.updated_at.clone()).unwrap_or_default(),
                })
            })
            .collect();
        let config = json!({
            "provider": state.provider.clone(),
            "intervalSec": state.interval_sec,
            "colorPattern": state.color_pattern.clone(),
            "columns": state.columns.clone(),
            "sort": state.sort.clone(),
            "language": state.language.clone(),
            "pinyinNames": state.pinyin_names,
            "showIndices": state.show_indices,
            "showIndexPoints": state.show_index_points,
        });
        self.post(&json!({
            "type": "snapshot",
            "rows": rows,
            "config": config,
            "positions": state.positions.clone(),
            "indices": indices,
            "error": error,
            "message": message,
        }));
    }

    fn on_message(&mut self, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else { return };
        let kind = message.get("type").and_then(Value::as_str).unwrap_or("");
        let mut state = self.load_state();
        self.language = state.language.clone();
        match kind {
            "ready" => {
                self.snapshot(&state, true, None);
                if let Some(action) = self.pending_ui.take() {
                    self.post(&json!({"type": "ui", "action": action}));
                }
            }
            "refresh" => self.snapshot(&state, true, None),
            "ui-ack" => self.pending_ui = None,
            "search" => {
                let query = message.get("query").and_then(Value::as_str).unwrap_or("");
                let items = suggest(query, &state.provider);
                self.post(&json!({"type": "suggest", "query": query, "items": items}));
            }
            "add" => self.add_symbol(&mut state, &message),
            "remove" => {
                let doomed: BTreeSet<String> = message
                    .get("symbols")
                    .and_then(Value::as_array)
                    .map(|symbols| symbols.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                state.watchlist.retain(|entry| !doomed.contains(&entry.symbol));
                for symbol in &doomed {
                    state.positions.remove(symbol);
                }
                self.save_state(&state);
                self.snapshot(&state, true, None);
            }
            "order" => {
                let wanted: Vec<String> = message
                    .get("symbols")
                    .and_then(Value::as_array)
                    .map(|symbols| symbols.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                let mut by_symbol: BTreeMap<String, WatchEntry> =
                    state.watchlist.drain(..).map(|entry| (entry.symbol.clone(), entry)).collect();
                let mut ordered = Vec::with_capacity(by_symbol.len());
                for symbol in &wanted {
                    if let Some(entry) = by_symbol.remove(symbol) {
                        ordered.push(entry);
                    }
                }
                ordered.extend(by_symbol.into_values());
                state.watchlist = ordered;
                state.sort = None;
                self.save_state(&state);
                self.snapshot(&state, false, None);
            }
            "sort" => {
                let column = message.get("column").and_then(Value::as_str).unwrap_or("");
                state.sort = if column.is_empty() {
                    None
                } else {
                    Some(Sort {
                        column: column.to_string(),
                        desc: message.get("desc").and_then(Value::as_bool).unwrap_or(false),
                    })
                };
                self.save_state(&state);
                self.snapshot(&state, false, None);
            }
            "config" => {
                if let Some(patch) = message.get("patch") {
                    if let Some(provider) = patch.get("provider").and_then(Value::as_str) {
                        if provider == "sina" || provider == "tencent" {
                            state.provider = provider.to_string();
                        }
                    }
                    if let Some(pattern) = patch.get("colorPattern").and_then(Value::as_str) {
                        if pattern == "redUp" || pattern == "greenUp" || pattern == "none" {
                            state.color_pattern = pattern.to_string();
                        }
                    }
                    if let Some(interval) = patch.get("intervalSec").and_then(Value::as_u64) {
                        state.interval_sec = (interval as u32).clamp(1, 300);
                    }
                    if let Some(language) = patch.get("language").and_then(Value::as_str) {
                        if language == "zh" || language == "en" {
                            state.language = language.to_string();
                        }
                    }
                    if let Some(pinyin_names) = patch.get("pinyinNames").and_then(Value::as_bool) {
                        state.pinyin_names = pinyin_names;
                    }
                    if let Some(show) = patch.get("showIndices").and_then(Value::as_bool) {
                        state.show_indices = show;
                    }
                    if let Some(show) = patch.get("showIndexPoints").and_then(Value::as_bool) {
                        state.show_index_points = show;
                    }
                    if let Some(columns) = patch.get("columns").and_then(Value::as_array) {
                        let picked: Vec<String> = columns
                            .iter()
                            .filter_map(Value::as_str)
                            .filter(|c| COLUMNS.contains(c))
                            .map(str::to_string)
                            .collect();
                        if !picked.is_empty() {
                            state.columns = picked;
                        }
                    }
                }
                self.save_state(&state);
                self.snapshot(&state, true, None);
            }
            "position" => {
                let symbol = normalize_symbol(message.get("symbol").and_then(Value::as_str).unwrap_or(""));
                if !symbol.is_empty() {
                    let cost = message.get("cost").and_then(Value::as_str).unwrap_or("").trim().to_string();
                    let qty = message.get("qty").and_then(Value::as_str).unwrap_or("").trim().to_string();
                    if cost.is_empty() && qty.is_empty() {
                        state.positions.remove(&symbol);
                    } else {
                        state.positions.insert(
                            symbol,
                            Position {
                                cost: cost.parse::<f64>().unwrap_or(0.0),
                                qty: qty.parse::<f64>().unwrap_or(0.0),
                            },
                        );
                    }
                    self.save_state(&state);
                    self.snapshot(&state, false, None);
                }
            }
            "rename" => {
                let symbol = normalize_symbol(message.get("symbol").and_then(Value::as_str).unwrap_or(""));
                let name = message.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
                for entry in &mut state.watchlist {
                    if entry.symbol == symbol {
                        entry.custom_name = if name.is_empty() { None } else { Some(name.clone()) };
                        break;
                    }
                }
                self.save_state(&state);
                self.snapshot(&state, false, None);
            }
            "open" => {
                let symbol = message.get("symbol").and_then(Value::as_str).unwrap_or("");
                self.open_quote_page(symbol);
            }
            _ => {}
        }
    }

    fn add_symbol(&mut self, state: &mut State, message: &Value) {
        let raw = message
            .get("symbol")
            .and_then(Value::as_str)
            .or_else(|| message.get("input").and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_string();
        let name_hint = message.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let symbol = normalize_symbol(&raw);
        if symbol.is_empty() {
            let message = self.tr("无法识别代码：", "Unrecognized symbol: ").to_owned() + &raw;
            self.toast("error", &message);
            return;
        }
        if state.watchlist.iter().any(|entry| entry.symbol == symbol) {
            let label = if name_hint.is_empty() { display_code(&symbol) } else { name_hint };
            let message = label + self.tr(" 已在自选中", " is already in the watchlist");
            self.toast("info", &message);
            return;
        }
        let entry = WatchEntry { symbol: symbol.clone(), market: market_of(&symbol).to_string(), custom_name: None };
        let mut probe = state.clone();
        probe.watchlist = vec![entry.clone()];
        let fetched = fetch_quotes(&probe);
        if let Some(error) = fetched.error {
            let message = self.tr("查询行情失败：", "Quote request failed: ").to_owned() + &error.to_string();
            self.toast("error", &message);
            return;
        }
        let quotes = fetched.quotes;
        let Some(quote) = quotes.get(&symbol) else {
            let label = if name_hint.is_empty() { raw.clone() } else { name_hint.clone() };
            let message = self.tr("未找到行情：", "No quote found for ").to_owned() + &label;
            self.toast("error", &message);
            return;
        };
        let name = if name_hint.is_empty() { quote.name.clone() } else { name_hint.clone() };
        self.quotes.insert(symbol.clone(), quote.clone());
        state.watchlist.push(entry);
        self.save_state(state);
        let message = if self.language == "en" {
            format!("Added {} {}", display_code(&symbol), name)
        } else {
            format!("已添加 {} {}", display_code(&symbol), name)
        };
        self.snapshot(state, true, Some(&message));
    }

    fn open_quote_page(&self, symbol: &str) {
        if symbol.is_empty() {
            return;
        }
        let url = if let Some(rest) = symbol.strip_prefix("gb_") {
            format!("https://gu.qq.com/us{}/gp", rest.to_ascii_uppercase())
        } else if let Some(rest) = symbol.strip_prefix("btc_") {
            format!("https://finance.sina.com.cn/money/forex/hq/{}.shtml", rest.to_ascii_uppercase())
        } else {
            format!("https://gu.qq.com/{symbol}/gp")
        };
        if let Err(error) = host::open_url(&url) {
            let message = self.tr("无法打开行情页：", "Could not open the quote page: ").to_owned() + &error.to_string();
            self.toast("error", &message);
        }
    }
}

impl Plugin for Stocker {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        host::log(LogLevel::Info, "stocker: activated");
        Ok(())
    }

    fn run_command(&mut self, id: &str, _ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        let _ = host::reveal_view(VIEW_ID);
        let state = self.load_state();
        self.language = state.language.clone();
        match id {
            "refresh" => self.snapshot(&state, true, None),
            "add" | "settings" | "manage" => {
                self.post(&json!({"type": "ui", "action": id}));
                self.pending_ui = Some(id.to_string());
            }
            _ => {}
        }
        Ok(None)
    }
}

impl Views for Stocker {
    fn render(&mut self, _view: &str, _viewport: Option<Viewport>, _ctx: &Invocation) -> Result<View, Error> {
        Ok(View::message("Stocker"))
    }

    fn handle(&mut self, _view: &str, event: ViewEvent, _ctx: &Invocation) -> Result<(), Error> {
        if let ViewEvent::Message(text) = event {
            self.on_message(&text);
        }
        Ok(())
    }
}

register_plugin!(Stocker, views);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    use openidea_plugin::HttpResponse;

    const TENCENT_QUOTES: &[u8] = include_bytes!("../../tests/fixtures/tencent_quotes.txt");
    const TENCENT_SUGGEST: &[u8] = include_bytes!("../../tests/fixtures/tencent_suggest_maotai.txt");
    const SINA_QUOTES: &[u8] = include_bytes!("../../tests/fixtures/sina_quotes.txt");
    const SINA_SUGGEST: &[u8] = include_bytes!("../../tests/fixtures/sina_suggest_600519.txt");

    fn mock() -> MockHost {
        let host = MockHost::install().with_capabilities(&[
            "storage",
            "net:qt.gtimg.cn",
            "net:smartbox.gtimg.cn",
            "net:hq.sinajs.cn",
            "net:suggest3.sinajs.cn",
        ]);
        host.on_fetch(|request| {
            let body = if request.url.contains("qt.gtimg.cn") {
                TENCENT_QUOTES.to_vec()
            } else if request.url.contains("smartbox.gtimg.cn") {
                TENCENT_SUGGEST.to_vec()
            } else if request.url.contains("hq.sinajs.cn") {
                SINA_QUOTES.to_vec()
            } else {
                SINA_SUGGEST.to_vec()
            };
            Ok(HttpResponse { status: 200, headers: Vec::new(), body })
        });
        host
    }

    fn last_snapshot(host: &MockHost) -> Value {
        let messages = host.view_messages();
        let (_, text) = messages.last().expect("a message");
        serde_json::from_str(text).expect("JSON")
    }

    #[test]
    fn parses_tencent_quotes() {
        let quotes = parse_tencent(&decode_gbk(TENCENT_QUOTES));
        assert_eq!(quotes["sh600519"].name, "贵州茅台");
        assert!(quotes["sh600519"].price.is_some());
        assert!(quotes["sh600519"].price.unwrap() > 0.0);
        assert_eq!(quotes["hk00700"].name, "腾讯控股");
        assert_eq!(quotes["gb_aapl"].name, "苹果");
        assert_eq!(quotes["sh000001"].name, "上证指数");
    }

    #[test]
    fn parses_sina_quotes() {
        let quotes = parse_sina(&decode_gbk(SINA_QUOTES));
        assert_eq!(quotes["sh600519"].name, "贵州茅台");
        assert!(quotes["sh600519"].price.is_some());
        assert!(quotes["sh600519"].price.unwrap() > 0.0);
        assert_eq!(quotes["hk00700"].name, "腾讯控股");
        assert_eq!(quotes["gb_aapl"].name, "苹果");
        assert!(quotes.contains_key("btc_btcbtcdollar"));
    }

    #[test]
    fn converts_chinese_names_to_pinyin() {
        assert_eq!(to_pinyin_name("贵州茅台"), "GuiZhouMaoTai");
        assert_eq!(to_pinyin_name("科创50ETF华夏"), "KeChuang50ETFHuaXia");
        assert_eq!(to_pinyin_name("Apple"), "Apple");
    }

    #[test]
    fn normalizes_symbols() {
        assert_eq!(normalize_symbol("600519"), "sh600519");
        assert_eq!(normalize_symbol("000001"), "sz000001");
        assert_eq!(normalize_symbol("00700"), "hk00700");
        assert_eq!(normalize_symbol("AAPL"), "gb_aapl");
        assert_eq!(normalize_symbol("  sh600519 "), "sh600519");
        assert_eq!(normalize_symbol("430047"), "bj430047");
    }

    #[test]
    fn searches_by_name_and_code() {
        let host = mock();
        let items = suggest("茅台", "tencent");
        assert_eq!(items[0].symbol, "sh600519");
        assert_eq!(items[0].name, "贵州茅台");
        let items = suggest("600519", "sina");
        assert!(items.iter().any(|item| item.symbol == "sh600519"));
        assert_eq!(host.requests().len(), 2);
    }

    #[test]
    fn ready_posts_a_snapshot_with_default_indices() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["type"], "snapshot");
        assert_eq!(snapshot["rows"].as_array().unwrap().len(), 3);
        assert_eq!(snapshot["rows"][0]["name"], "上证指数");
        assert_eq!(snapshot["config"]["provider"], "tencent");
        assert_eq!(snapshot["config"]["language"], "zh");
        assert_eq!(snapshot["config"]["pinyinNames"], false);
        assert_eq!(snapshot["rows"][0]["pinyinName"], "ShangZhengZhiShu");
        assert_eq!(snapshot["indices"].as_array().unwrap().len(), 4);
        assert_eq!(snapshot["indices"][3]["symbol"], "sh000680");
        assert_eq!(snapshot["indices"][3]["name"], "科创综指");
        assert!(snapshot["indices"][3]["percent"].is_number());
    }

    #[test]
    fn empty_primary_response_falls_back_to_the_alternate_provider() {
        let host = MockHost::install().with_capabilities(&[
            "storage",
            "net:qt.gtimg.cn",
            "net:smartbox.gtimg.cn",
            "net:hq.sinajs.cn",
            "net:suggest3.sinajs.cn",
        ]);
        host.on_fetch(|request| {
            // Tencent answers 200 with an empty body; Sina has the requested stock.
            let body = if request.url.contains("hq.sinajs.cn") { SINA_QUOTES.to_vec() } else { Vec::new() };
            Ok(HttpResponse { status: 200, headers: Vec::new(), body })
        });
        let state = State {
            watchlist: vec![WatchEntry { symbol: "sh600519".into(), market: "AShare".into(), custom_name: None }],
            ..Default::default()
        };
        let fetched = fetch_quotes(&state);
        assert!(fetched.error.is_none());
        assert_eq!(fetched.quotes["sh600519"].name, "贵州茅台");
        assert!(fetched.quotes["sh600519"].price.is_some());
        assert!(host.requests().iter().any(|request| request.url.contains("hq.sinajs.cn")));
    }

    #[test]
    fn empty_responses_are_reported_as_errors() {
        let host = MockHost::install().with_capabilities(&[
            "storage",
            "net:qt.gtimg.cn",
            "net:smartbox.gtimg.cn",
            "net:hq.sinajs.cn",
            "net:suggest3.sinajs.cn",
        ]);
        host.on_fetch(|_| Ok(HttpResponse { status: 200, headers: Vec::new(), body: Vec::new() }));
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        let snapshot = last_snapshot(&host);
        assert!(snapshot["error"].as_str().is_some());
        assert!(snapshot["rows"][0]["price"].is_null());
    }

    #[test]
    fn failed_refresh_keeps_cached_quotes_but_marks_them_stale() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        let first = last_snapshot(&host);
        assert!(first["error"].is_null());
        let cached = first["rows"][0]["price"].clone();
        assert!(cached.is_number());

        // Both providers now answer 200 with an empty body.
        host.on_fetch(|_| Ok(HttpResponse { status: 200, headers: Vec::new(), body: Vec::new() }));
        plugin.on_message(r#"{"type":"refresh"}"#);
        let second = last_snapshot(&host);
        assert!(second["error"].as_str().is_some());
        assert_eq!(second["rows"][0]["price"], cached);
    }

    #[test]
    fn add_position_rename_and_remove() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        plugin.on_message(r#"{"type":"add","symbol":"sh600519","name":"贵州茅台"}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["rows"].as_array().unwrap().len(), 4);
        assert_eq!(snapshot["message"], "已添加 600519 贵州茅台");

        plugin.on_message(r#"{"type":"position","symbol":"sh600519","cost":"1500","qty":"100"}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["positions"]["sh600519"]["qty"], 100.0);
        assert_eq!(snapshot["positions"]["sh600519"]["cost"], 1500.0);

        plugin.on_message(r#"{"type":"rename","symbol":"sh600519","name":"茅台"}"#);
        let snapshot = last_snapshot(&host);
        let row = snapshot["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["symbol"] == "sh600519")
            .unwrap();
        assert_eq!(row["name"], "茅台");

        plugin.on_message(r#"{"type":"remove","symbols":["sh600519"]}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["rows"].as_array().unwrap().len(), 3);
        assert!(snapshot["positions"].get("sh600519").is_none());
    }

    #[test]
    fn config_and_sort_are_persisted() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        plugin.on_message(r#"{"type":"sort","column":"percent","desc":true}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["config"]["sort"]["column"], "percent");
        assert_eq!(snapshot["config"]["sort"]["desc"], true);

        plugin.on_message(
            r#"{"type":"config","patch":{"intervalSec":20,"colorPattern":"greenUp","columns":["code","name","price"]}}"#,
        );
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["config"]["intervalSec"], 20);
        assert_eq!(snapshot["config"]["colorPattern"], "greenUp");
        assert_eq!(snapshot["config"]["columns"].as_array().unwrap().len(), 3);

        plugin.on_message(r#"{"type":"config","patch":{"language":"en","pinyinNames":true}}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["config"]["language"], "en");
        assert_eq!(snapshot["config"]["pinyinNames"], true);
        assert_eq!(snapshot["indices"][0]["name"], "Shanghai Composite");

        plugin.on_message(r#"{"type":"config","patch":{"showIndices":false,"showIndexPoints":false}}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["config"]["showIndices"], false);
        assert_eq!(snapshot["config"]["showIndexPoints"], false);
    }

    #[test]
    fn old_state_without_index_options_keeps_them_visible() {
        let state: State = serde_json::from_str(
            r#"{"provider":"tencent","intervalSec":10,"colorPattern":"redUp",
                "columns":["code","name"],"watchlist":[],"positions":{},
                "language":"zh","pinyinNames":false}"#,
        )
        .unwrap();
        assert!(state.show_indices);
        assert!(state.show_index_points);
    }

    #[test]
    fn accepts_one_second_refresh_and_no_color() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        plugin.on_message(r#"{"type":"config","patch":{"intervalSec":1,"colorPattern":"none"}}"#);
        let snapshot = last_snapshot(&host);
        assert_eq!(snapshot["config"]["intervalSec"], 1);
        assert_eq!(snapshot["config"]["colorPattern"], "none");
    }

    #[test]
    fn order_keeps_the_watchlist_in_the_requested_order() {
        let host = mock();
        let mut plugin = Stocker::default();
        plugin.on_message(r#"{"type":"ready"}"#);
        plugin.on_message(r#"{"type":"order","symbols":["sz399006","sh000001","sz399001"]}"#);
        let snapshot = last_snapshot(&host);
        let symbols: Vec<&str> =
            snapshot["rows"].as_array().unwrap().iter().map(|row| row["symbol"].as_str().unwrap()).collect();
        assert_eq!(symbols, ["sz399006", "sh000001", "sz399001"]);
    }
}
