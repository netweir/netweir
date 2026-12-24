// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! Field values in the common item schema's shapes, from what schema.org
//! data or page text holds: prices as decimal strings, ISO 4217 codes,
//! ISO 8601 dates, and small objects for brands, ratings, breadcrumbs,
//! images and salaries. A value that can't be read is None, never a guess.

use serde_json::{Map, Value, json};
use url::Url;

use crate::Node;
use crate::date::Civil;

/// A price and its currency, as the item fields hold them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PriceFields {
    /// Decimal digits, as written: `"1299.00"`, never a float.
    pub price: Option<String>,
    /// ISO 4217, only when the page says which currency.
    pub currency: Option<String>,
    /// What the page wrote: `$`, `€`, `USD`.
    pub currency_raw: Option<String>,
}

/// A price from structured data: a number, or a string. schema.org
/// writes prices with a point for decimals and nothing else (`"59.990"`
/// is fifty-nine and change), so a string in that form is taken as it
/// is; anything else (`"£1,299.00"`, `"1.299,00 €"`) is read as page text.
pub fn price_fields(v: &Value) -> PriceFields {
    match v {
        Value::Number(n) => PriceFields {
            price: decimal(n),
            ..PriceFields::default()
        },
        Value::String(s) if plain_decimal(s.trim()) => PriceFields {
            price: Some(s.trim().trim_start_matches('+').to_string()),
            ..PriceFields::default()
        },
        Value::String(s) => price_text(s),
        _ => PriceFields::default(),
    }
}

/// A price as a page shows it, read by [`crate::price::parse_price`]:
/// `1.299 €` is 1299, as a German shop means it.
pub fn price_text(text: &str) -> PriceFields {
    match crate::price::parse_price(text) {
        Some(p) => PriceFields {
            price: Some(p.amount),
            currency: p
                .currency
                .as_deref()
                .and_then(crate::price::currency_code)
                .map(str::to_string),
            currency_raw: p.currency,
        },
        None => PriceFields::default(),
    }
}

/// `12`, `-3.50`, `+0.5`: digits with at most one point, nothing else.
fn plain_decimal(s: &str) -> bool {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// A currency as written (`"EUR"`, `"£"`): its ISO code when it names
/// only one, and the text itself.
pub fn currency(v: &Value) -> PriceFields {
    let Some(raw) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
        return PriceFields::default();
    };
    PriceFields {
        price: None,
        currency: crate::price::currency_code(raw).map(str::to_string),
        currency_raw: Some(raw.to_string()),
    }
}

/// `InStock` or `OutOfStock`, from a schema.org availability (any of its
/// URL forms) or from English text that says so.
pub fn availability(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    let word = s.rsplit('/').next().unwrap_or(s).to_ascii_lowercase();
    const IN: [&str; 7] = [
        "instock",
        "limitedavailability",
        "preorder",
        "presale",
        "backorder",
        "onlineonly",
        "instoreonly",
    ];
    const OUT: [&str; 3] = ["outofstock", "soldout", "discontinued"];
    let found = if IN.contains(&word.as_str()) {
        "InStock"
    } else if OUT.contains(&word.as_str()) {
        "OutOfStock"
    } else {
        let lower = s.to_lowercase();
        if ["out of stock", "sold out", "unavailable", "not available"]
            .iter()
            .any(|p| lower.contains(p))
        {
            "OutOfStock"
        } else if lower.contains("in stock") {
            "InStock"
        } else {
            return None;
        }
    };
    Some(found.to_string())
}

/// Every valid product code in a Product's code properties, once each.
pub fn gtins(props: &Map<String, Value>) -> Option<Value> {
    const KEYS: [&str; 8] = [
        "gtin13", "gtin12", "gtin14", "gtin8", "gtin", "isbn", "issn", "upc",
    ];
    let mut out: Vec<Value> = Vec::new();
    let mut seen = Vec::new();
    for key in KEYS {
        for value in each(props.get(key)) {
            let text = match value {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            let Some(mut g) = crate::gtin::parse(&text) else {
                continue;
            };
            // The schema's codes are digits, and an ISBN-10 can end in X.
            if g.value.ends_with('X') {
                let Some(isbn13) = crate::gtin::isbn13_of(&g.value) else {
                    continue;
                };
                g = crate::gtin::Gtin {
                    kind: "isbn13",
                    value: isbn13,
                };
            }
            if !seen.contains(&g.value) {
                seen.push(g.value.clone());
                out.push(json!({"type": g.kind, "value": g.value}));
            }
        }
    }
    (!out.is_empty()).then_some(Value::Array(out))
}

/// `{name}` from a name, or a Brand or Organization.
pub fn brand(v: &Value) -> Option<Value> {
    each(Some(v))
        .find_map(|b| match b {
            Value::Object(o) => o.get("name").and_then(text),
            other => text(other),
        })
        .map(|name| json!({"name": name}))
}

/// `{rating_value, best_rating, review_count}` from an AggregateRating
/// or text such as `3.8 (7 reviews)` or `4.5 out of 5`.
pub fn rating(v: &Value) -> Option<Value> {
    let (value, best, count) = match v {
        Value::Object(o) => (
            o.get("ratingValue").and_then(number)?,
            o.get("bestRating").and_then(number),
            o.get("reviewCount")
                .or_else(|| o.get("ratingCount"))
                .and_then(count),
        ),
        Value::String(s) => rating_text(s)?,
        _ => return None,
    };
    Some(json!({"rating_value": value, "best_rating": best, "review_count": count}))
}

fn rating_text(s: &str) -> Option<(f64, Option<f64>, Option<i64>)> {
    static VALUE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(\d+(?:[.,]\d+)?)(?:\s*(?:/|out of|of)\s*(\d+(?:[.,]\d+)?))?").unwrap()
    });
    static COUNT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)(\d[\d,.]*)\s*(?:reviews?|ratings?|votes?)").unwrap()
    });
    let caps = VALUE.captures(s)?;
    let float = |m: regex::Match<'_>| m.as_str().replace(',', ".").parse::<f64>().ok();
    let value = float(caps.get(1)?)?;
    // "7 reviews" alone is a count, not a rating.
    if COUNT
        .captures(s)
        .is_some_and(|c| c.get(1).map(|m| m.start()) == caps.get(1).map(|m| m.start()))
    {
        return None;
    }
    let best = caps.get(2).and_then(float);
    let count = COUNT
        .captures(s)
        .and_then(|c| count(&Value::String(c[1].to_string())));
    Some((value, best, count))
}

/// `[{name, url}]` from a BreadcrumbList (or its list of ListItems), in
/// position order, URLs absolute.
pub fn breadcrumbs(v: &Value, base: Option<&Url>) -> Option<Value> {
    let list = match v {
        Value::Object(o) => o.get("itemListElement")?,
        other => other,
    };
    let mut items: Vec<(f64, usize, Value)> = Vec::new();
    for (i, item) in each(Some(list)).enumerate() {
        let Value::Object(o) = item else { continue };
        let inner = o.get("item");
        let name = o
            .get("name")
            .and_then(text)
            .or_else(|| inner.and_then(|i| i.get("name")).and_then(text));
        let Some(name) = name else { continue };
        let url = match inner {
            Some(Value::String(u)) => Some(u.as_str()),
            Some(Value::Object(i)) => i
                .get("@id")
                .or_else(|| i.get("url"))
                .and_then(Value::as_str),
            _ => o.get("url").and_then(Value::as_str),
        }
        .and_then(|u| absolute(u, base));
        let position = o.get("position").and_then(number).unwrap_or(f64::MAX);
        items.push((position, i, json!({"name": name, "url": url})));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    (!items.is_empty()).then(|| Value::Array(items.into_iter().map(|(_, _, v)| v).collect()))
}

/// An ISO 8601 date (`2026-10-01`), or date and time with the zone the
/// text gave (`2026-10-01T09:30:00+02:00`), from any date
/// [`crate::date::parse_date`] reads. Relative dates count from `now`.
pub fn iso_date(v: &Value, now: Civil) -> Option<String> {
    let s = v.as_str()?;
    let parsed = crate::date::parse_date(s, None, now)?;
    let c = parsed.naive()?;
    let timed = s.contains(':') || (c.hour, c.minute, c.second, c.micro) != (0, 0, 0, 0);
    let mut out = format!("{:04}-{:02}-{:02}", c.year, c.month, c.day);
    if timed {
        out.push_str(&format!("T{:02}:{:02}:{:02}", c.hour, c.minute, c.second));
        if c.micro != 0 {
            out.push_str(&format!(".{:06}", c.micro));
        }
        if let crate::date::Zone::Offset(o) = parsed.zone {
            if o == 0 {
                out.push('Z');
            } else {
                let sign = if o < 0 { '-' } else { '+' };
                let o = o.unsigned_abs();
                out.push_str(&format!("{sign}{:02}:{:02}", o / 3600, o % 3600 / 60));
            }
        }
    }
    Some(out)
}

/// `{raw, value_min, value_max, rate_type, currency, currency_raw}` from
/// a MonetaryAmount or text such as `£30,000 - £40,000 a year`.
pub fn salary(v: &Value) -> Option<Value> {
    match v {
        Value::Object(o) => {
            let money = o.get("currency").map(currency).unwrap_or_default();
            let value = o.get("value")?;
            let (min, max, unit) = match value {
                Value::Object(q) => {
                    let one = q.get("value").and_then(amount);
                    (
                        q.get("minValue").and_then(amount).or_else(|| one.clone()),
                        q.get("maxValue").and_then(amount).or(one),
                        q.get("unitText").and_then(Value::as_str),
                    )
                }
                other => (
                    amount(other),
                    amount(other),
                    o.get("unitText").and_then(Value::as_str),
                ),
            };
            min.as_ref().or(max.as_ref())?;
            Some(json!({
                "raw": null, "value_min": min, "value_max": max,
                "rate_type": unit.and_then(rate_type),
                "currency": money.currency, "currency_raw": money.currency_raw,
            }))
        }
        Value::String(s) => salary_text(s),
        _ => None,
    }
}

fn salary_text(s: &str) -> Option<Value> {
    static RANGE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\s*(?:-|–|—|\bto\b)\s*").unwrap());
    let mut parts = RANGE
        .split(s)
        .filter(|p| p.chars().any(|c| c.is_ascii_digit()));
    let first = parts.next()?;
    let low = thousands(first)?;
    let high = parts
        .next()
        .and_then(thousands)
        .unwrap_or_else(|| low.clone());
    let raw = low.currency.clone().or(high.currency.clone());
    Some(json!({
        "raw": s, "value_min": low.amount, "value_max": high.amount,
        "rate_type": rate_type(s),
        "currency": raw.as_deref().and_then(crate::price::currency_code),
        "currency_raw": raw,
    }))
}

/// A price where `30k` means 30000.
fn thousands(part: &str) -> Option<crate::price::Price> {
    let mut p = crate::price::parse_price(part)?;
    let after_digits = part
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    if after_digits.starts_with(['k', 'K']) {
        let n: f64 = p.amount.parse().ok()?;
        p.amount = format!("{}", (n * 1000.0).round() as i64);
    }
    Some(p)
}

/// `hourly`, `daily`, `weekly`, `monthly` or `annual`, from schema.org's
/// unitText (`HOUR`) or the way a salary is written (`a year`, `/hr`).
fn rate_type(s: &str) -> Option<&'static str> {
    let lower = s.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has(&["hour", "/hr", "p/h", "per hr"]) {
        Some("hourly")
    } else if has(&["day", "daily", "/d"]) && !has(&["days ago"]) {
        Some("daily")
    } else if has(&["week", "/wk"]) {
        Some("weekly")
    } else if has(&["month", "/mo", "pcm"]) {
        Some("monthly")
    } else if has(&["year", "annum", "annual", "/yr", " pa", "p.a."]) {
        Some("annual")
    } else {
        None
    }
}

/// `full-time`, `part-time` and so on from schema.org's codes, as the
/// common item schema writes them; other words as written. Several are
/// joined with commas.
pub fn employment_type(v: &Value) -> Option<String> {
    let words: Vec<String> = each(Some(v))
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(|w| {
            match w.to_ascii_uppercase().replace(['-', ' '], "_").as_str() {
                "FULL_TIME" => "full-time",
                "PART_TIME" => "part-time",
                "CONTRACTOR" | "CONTRACT" => "contract",
                "TEMPORARY" => "temporary",
                "INTERN" | "INTERNSHIP" => "internship",
                "VOLUNTEER" => "volunteer",
                "PER_DIEM" => "per diem",
                _ => w,
            }
            .to_string()
        })
        .collect();
    (!words.is_empty()).then(|| words.join(", "))
}

/// `{url}` for the first image in a URL, an ImageObject or a list.
pub fn image(v: &Value, base: Option<&Url>) -> Option<Value> {
    each(Some(v)).find_map(|i| image_url(i, base).map(|url| json!({"url": url})))
}

/// `[{url}]` for every image, once each.
pub fn images(v: &Value, base: Option<&Url>) -> Option<Value> {
    let mut urls: Vec<String> = Vec::new();
    for url in each(Some(v)).filter_map(|i| image_url(i, base)) {
        if !urls.contains(&url) {
            urls.push(url);
        }
    }
    (!urls.is_empty())
        .then(|| Value::Array(urls.into_iter().map(|url| json!({"url": url})).collect()))
}

fn image_url(v: &Value, base: Option<&Url>) -> Option<String> {
    let url = match v {
        Value::String(s) => s.as_str(),
        Value::Object(o) => ["url", "contentUrl", "@id"]
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_str))?,
        _ => return None,
    };
    absolute(url, base)
}

/// Text as a reader would see it: tags dropped, entities decoded,
/// whitespace collapsed. A number is its digits; a list, its first item.
pub fn text(v: &Value) -> Option<String> {
    let s = match v {
        // Blocks kept apart, so "<p>a</p><p>b</p>" is "a b", not "ab".
        Value::String(s) if s.contains(['<', '&']) => {
            crate::markdown::clean_text(crate::Document::parse(s).root())
        }
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(list) => return list.iter().find_map(text),
        _ => return None,
    };
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

/// `{address_raw, street_address, ...}` from a PostalAddress, or from
/// an address written as text (which fills `address_raw` alone). The
/// raw form of a PostalAddress is its parts joined, street first.
pub fn address(v: &Value) -> Option<Value> {
    let Value::Object(o) = v else {
        return text(v).map(|t| address_text(&t));
    };
    let part = |k: &str| match o.get(k) {
        Some(Value::Object(inner)) => inner.get("name").and_then(text),
        Some(other) => text(other),
        None => None,
    };
    let street = part("streetAddress");
    let locality = part("addressLocality");
    let region = part("addressRegion");
    let postal = part("postalCode");
    let country = part("addressCountry");
    let raw: Vec<&str> = [&street, &locality, &region, &postal, &country]
        .into_iter()
        .filter_map(|p| p.as_deref())
        .collect();
    if raw.is_empty() {
        return None;
    }
    Some(json!({
        "address_raw": raw.join(", "),
        "street_address": street,
        "address_city": null,
        "address_locality": locality,
        "address_region": region,
        "address_country": country,
        "postal_code": postal,
        "postal_code_aux": null,
        "latitude": null,
        "longitude": null,
    }))
}

/// `address` with the latitude and longitude of a GeoCoordinates, made
/// an address of its own (no raw text) when there was none.
pub(crate) fn with_geo(address: Option<Value>, geo: &Value) -> Option<Value> {
    let Value::Object(geo) = geo else {
        return address;
    };
    let coordinate = |k: &str| geo.get(k).and_then(number);
    let (Some(lat), Some(lon)) = (coordinate("latitude"), coordinate("longitude")) else {
        return address;
    };
    let mut a = address.unwrap_or_else(|| {
        let mut empty = address_text("");
        empty["address_raw"] = Value::Null;
        empty
    });
    a["latitude"] = json!(lat);
    a["longitude"] = json!(lon);
    Some(a)
}

/// `{value, unit_code, area_type, raw}` from a QuantitativeValue
/// (`unitCode` MTK, FTK or ACR) or text such as `120 m²`, `1,250 sq ft`
/// or `0.5 acres`. `area_type` is left null for the caller.
pub fn area(v: &Value) -> Option<Value> {
    static AREA: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)(\d[\d,.]*)\s*(m²|m2\b|sq\.?\s*m\b|sqm\b|square met(?:er|re)s?|sq\.?\s*ft\b|sqft\b|ft²|square f(?:ee|oo)t|acres?\b)",
        )
        .unwrap()
    });
    let unit = |u: &str| {
        let u = u.to_ascii_lowercase();
        Some(match u.as_str() {
            "mtk" => "SQMT",
            "ftk" => "SQFT",
            "acr" => "ACRE",
            _ if u.starts_with("acre") => "ACRE",
            _ if u.contains("ft") || u.contains("feet") || u.contains("foot") => "SQFT",
            _ if u.starts_with('m') || u.contains("met") || u.ends_with('m') => "SQMT",
            _ => return None,
        })
    };
    let (value, unit_code, raw) = match v {
        Value::Object(o) => {
            let value = o.get("value").and_then(number)?;
            let code = o
                .get("unitCode")
                .or_else(|| o.get("unitText"))
                .and_then(text)?;
            let shown = match o.get("value")? {
                Value::Number(n) => n.to_string(),
                other => text(other)?,
            };
            (value, unit(code.trim())?, format!("{shown} {code}"))
        }
        other => {
            let t = text(other)?;
            let c = AREA.captures(&t)?;
            let value = area_number(c[1].trim_end_matches(['.', ',']))?;
            (value, unit(&c[2])?, c[0].to_string())
        }
    };
    (value > 0.0)
        .then(|| json!({"value": value, "unit_code": unit_code, "area_type": null, "raw": raw}))
}

/// An area's number, written with either separator: `1,250.5`,
/// `1.250,5`, `85,5`, `1.250`. One separator followed by exactly three
/// digits groups thousands; otherwise it's the decimal point.
fn area_number(s: &str) -> Option<f64> {
    let (comma, point) = (s.rfind(','), s.rfind('.'));
    let decimal = match (comma, point) {
        (Some(c), Some(p)) => Some(c.max(p)),
        (Some(i), None) | (None, Some(i)) => {
            let after = &s[i + 1..];
            let grouped = after.len() == 3 && s[..i].len() <= 3 && !s[..i].is_empty();
            let one = s.matches([',', '.']).count() == 1;
            (!(grouped && one) && one).then_some(i)
        }
        (None, None) => None,
    };
    let digits: String = s
        .char_indices()
        .filter_map(|(i, ch)| match ch {
            '0'..='9' => Some(ch),
            _ if Some(i) == decimal => Some('.'),
            _ => None,
        })
        .collect();
    digits.parse().ok()
}

/// A whole number from a number, numeric text or a QuantitativeValue.
pub(crate) fn whole(v: &Value) -> Option<i64> {
    match v {
        Value::Object(o) => o.get("value").and_then(whole),
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// An address as written, in `address_raw`, the other parts null.
pub fn address_text(text: &str) -> Value {
    json!({
        "address_raw": text,
        "street_address": null,
        "address_city": null,
        "address_locality": null,
        "address_region": null,
        "address_country": null,
        "postal_code": null,
        "postal_code_aux": null,
        "latitude": null,
        "longitude": null,
    })
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// The weekday a word names, Monday first: `Mo`, `Mon`, `Monday`,
/// `Tues`, or a schema.org URL ending in the day.
fn weekday(word: &str) -> Option<usize> {
    let w = word
        .trim()
        .rsplit('/')
        .next()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if w.len() < 2 {
        return None;
    }
    if w == "weds" {
        return Some(2);
    }
    WEEKDAYS.iter().position(|d| {
        let d = d.to_ascii_lowercase();
        d.starts_with(&w) && (w.len() <= 3 || w == d || w == "tues" || w == "thur" || w == "thurs")
    })
}

/// The days a list such as `Mo-Fr`, `Mon – Wed, Sat` or `Saturday`
/// names, in order; None when any part isn't a day.
fn weekdays(list: &str) -> Option<Vec<usize>> {
    let mut days = Vec::new();
    for part in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once(['-', '–', '—']) {
            Some((a, b)) => {
                let (a, b) = (weekday(a)?, weekday(b)?);
                let mut d = a;
                loop {
                    days.push(d);
                    if d == b {
                        break;
                    }
                    d = (d + 1) % 7;
                }
            }
            None => days.push(weekday(part)?),
        }
    }
    (!days.is_empty()).then_some(days)
}

/// A time of day as `HH:MM:SS`, from `9`, `9:00`, `17:30:00`, `9am` or
/// `5.30 pm`.
pub(crate) fn clock(s: &str) -> Option<String> {
    static TIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^(\d{1,2})(?:[:.](\d{2}))?(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)?$")
            .unwrap()
    });
    let c = TIME.captures(s.trim())?;
    let mut h: u32 = c[1].parse().ok()?;
    let m: u32 = c.get(2).map_or(Some(0), |m| m.as_str().parse().ok())?;
    let sec: u32 = c.get(3).map_or(Some(0), |m| m.as_str().parse().ok())?;
    if let Some(half) = c.get(4) {
        if h == 0 || h > 12 {
            return None;
        }
        let pm = half.as_str().to_ascii_lowercase().starts_with('p');
        h = match (pm, h) {
            (false, 12) => 0,
            (true, 12) => 12,
            (true, h) => h + 12,
            (false, h) => h,
        };
    }
    (m < 60 && sec < 60 && (h < 24 || (h == 24 && m == 0 && sec == 0)))
        .then(|| format!("{h:02}:{m:02}:{sec:02}"))
}

/// The times written in `text`, as written: `9:00`, `9am`, `17.30`.
fn clock_tokens(text: &str) -> Vec<&str> {
    static TOKEN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)\b\d{1,2}(?:[:.]\d{2}){0,2}(?:\s*(?:am|pm|a\.m\.|p\.m\.))?")
            .unwrap()
    });
    TOKEN
        .find_iter(text)
        .map(|m| m.as_str().trim())
        .filter(|t| t.contains([':', '.']) || t.to_ascii_lowercase().contains(['a', 'p']))
        .collect()
}

/// One entry for each day `days` names, open from `opens` to `closes`.
fn hours_entries(days_raw: &str, days: &[usize], opens: &str, closes: &str) -> Vec<Value> {
    let (Some(o), Some(c)) = (clock(opens), clock(closes)) else {
        return Vec::new();
    };
    days.iter()
        .map(|d| {
            json!({
                "day_of_week": WEEKDAYS[*d],
                "opens": o,
                "closes": c,
                "raw_day_of_week": days_raw,
                "raw_opens": opens,
                "raw_closes": closes,
            })
        })
        .collect()
}

/// A row of an opening hours table: the day or days, and the rest of
/// the row, which must hold an opening and a closing time. Closed days
/// give nothing.
pub(crate) fn hours_row(days_raw: &str, rest: &str) -> Vec<Value> {
    let days_raw = days_raw.trim().trim_end_matches(':').trim();
    let Some(days) = weekdays(days_raw) else {
        return Vec::new();
    };
    match clock_tokens(rest).as_slice() {
        [opens, closes, ..] => hours_entries(days_raw, &days, opens, closes),
        _ => Vec::new(),
    }
}

/// `[{day_of_week, opens, closes, raw_...}]` from schema.org's
/// OpeningHoursSpecification, or from `openingHours` text such as
/// `Mo-Fr 09:00-17:30, Sa 10:00-14:00`. Closed days are left out.
pub fn opening_hours(v: &Value) -> Option<Value> {
    static SPAN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        let day = r"[A-Za-z]{2,9}\.?";
        let time = r"\d{1,2}(?:[:.]\d{2}){0,2}(?:\s*(?:am|pm))?";
        regex::Regex::new(&format!(
            r"(?i)({day}(?:\s*[-–,]\s*{day})*)\s*:?\s+({time})\s*[-–—]\s*({time})"
        ))
        .unwrap()
    });
    let mut out = Vec::new();
    // A week's hours, with room for split shifts and seasons; a page
    // listing more isn't listing one place's.
    for one in each(Some(v)).take(MAX_HOURS) {
        if out.len() >= MAX_HOURS {
            break;
        }
        match one {
            Value::Object(o) => {
                let (Some(opens), Some(closes)) = (
                    o.get("opens").and_then(text),
                    o.get("closes").and_then(text),
                ) else {
                    continue;
                };
                for day in each(o.get("dayOfWeek")) {
                    let Some(raw) = text(day) else { continue };
                    if let Some(d) = weekday(&raw) {
                        out.extend(hours_entries(&raw, &[d], &opens, &closes));
                    }
                }
            }
            other => {
                let Some(t) = text(other) else { continue };
                for c in SPAN.captures_iter(&t).take(MAX_HOURS) {
                    if let Some(days) = weekdays(&c[1]) {
                        out.extend(hours_entries(c[1].trim(), &days, &c[2], &c[3]));
                    }
                }
            }
        }
    }
    out.truncate(MAX_HOURS);
    (!out.is_empty()).then_some(Value::Array(out))
}

/// The most opening hours entries an item keeps.
const MAX_HOURS: usize = 100;

/// What kind of value a field holds, which decides how an element a
/// person picked for it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Clean text.
    Text,
    /// The element's HTML.
    Html,
    /// A link's `href` (or an image's source), absolute.
    Url,
    Price,
    Currency,
    CurrencyRaw,
    Availability,
    Gtin,
    Brand,
    Rating,
    Breadcrumbs,
    Date,
    Salary,
    EmploymentType,
    Image,
    Images,
    /// The text of each item (`li`, or each child) as a list.
    Texts,
    /// `{name, name_raw}`, from the organisation's name.
    Organization,
    /// `{raw}`, the place as written.
    Location,
    /// `[{name, name_raw, url}]`: each link's text and page, or the text.
    Authors,
    /// `{url, text}` for a link.
    Link,
    /// `{url, name}` for a page to request.
    Request,
    /// The first whole number in the text.
    Int,
    /// `[{url}]` for videos or audio: their sources, or links.
    Media,
    /// `{address_raw, ...}`: the address as written.
    Address,
    /// `{value, unit_code, area_type, raw}` from text such as `120 m²`.
    Area,
}

/// A field's value from an element a person chose for it.
pub fn from_element(
    kind: FieldKind,
    node: Node<'_>,
    base: Option<&Url>,
    now: Civil,
) -> Option<Value> {
    let words = || {
        let t = crate::markdown::clean_text(node);
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        (!t.is_empty()).then_some(t)
    };
    let string = |t: Option<String>| t.map(Value::String);
    match kind {
        FieldKind::Text => string(words()),
        FieldKind::Html => Some(Value::String(node.html())),
        FieldKind::Url => {
            let link = node
                .attr("href")
                .or_else(|| crate::markdown::image_source(node));
            string(link.and_then(|u| absolute(u, base)))
        }
        FieldKind::Price | FieldKind::Currency | FieldKind::CurrencyRaw => {
            from_text(kind, &words()?, base, now)
        }
        FieldKind::Availability => {
            let link = node.attr("href").map(|h| Value::String(h.to_string()));
            link.and_then(|l| availability(&l))
                .or_else(|| availability(&Value::String(words()?)))
                .map(Value::String)
        }
        FieldKind::Gtin => {
            let mut one = Map::new();
            one.insert("gtin".into(), Value::String(words()?));
            gtins(&one)
        }
        FieldKind::Brand => {
            let alt = || {
                std::iter::once(node)
                    .chain(node.descendants())
                    .find(|n| n.tag() == Some("img"))
                    .and_then(|img| img.attr("alt"))
                    .map(str::to_string)
            };
            brand(&Value::String(words().or_else(alt)?))
        }
        FieldKind::Rating => {
            let label = ["aria-label", "title", "data-rating", "content"]
                .iter()
                .find_map(|a| node.attr(a));
            label
                .and_then(|l| rating(&Value::String(l.to_string())))
                .or_else(|| rating(&Value::String(words()?)))
        }
        FieldKind::Breadcrumbs => {
            let items: Vec<Node<'_>> = node
                .descendants()
                .filter(|n| n.tag() == Some("li"))
                .collect();
            let items = if items.is_empty() {
                node.descendants()
                    .filter(|n| n.tag() == Some("a"))
                    .collect()
            } else {
                items
            };
            let list: Vec<Value> = items
                .into_iter()
                .filter_map(|item| {
                    let name = crate::markdown::clean_text(item);
                    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
                    if name.is_empty() {
                        return None;
                    }
                    let link = std::iter::once(item)
                        .chain(item.descendants())
                        .find_map(|n| n.attr("href"))
                        .and_then(|u| absolute(u, base));
                    Some(json!({"name": name, "url": link}))
                })
                .collect();
            (!list.is_empty()).then_some(Value::Array(list))
        }
        FieldKind::Date => {
            let attr = node.attr("datetime").or_else(|| node.attr("content"));
            attr.and_then(|a| iso_date(&Value::String(a.to_string()), now))
                .or_else(|| iso_date(&Value::String(words()?), now))
                .map(Value::String)
        }
        FieldKind::Salary => salary(&Value::String(words()?)),
        FieldKind::EmploymentType => employment_type(&Value::String(words()?)).map(Value::String),
        FieldKind::Image | FieldKind::Images => {
            let srcs: Vec<Value> = std::iter::once(node)
                .chain(node.descendants())
                .filter(|n| matches!(n.tag(), Some("img" | "source")))
                .filter_map(crate::markdown::image_source)
                .map(|s| Value::String(s.to_string()))
                .collect();
            match kind {
                FieldKind::Image => image(&Value::Array(srcs), base),
                _ => images(&Value::Array(srcs), base),
            }
        }
        FieldKind::Organization => {
            let name = words()?;
            Some(json!({"name": name, "name_raw": name}))
        }
        FieldKind::Location => Some(json!({"raw": words()?})),
        FieldKind::Authors => {
            let links: Vec<Value> = std::iter::once(node)
                .chain(node.descendants())
                .filter(|n| n.tag() == Some("a"))
                .filter_map(|a| {
                    let name = self::text(&Value::String(a.text()))?;
                    let mut one = json!({"name": name, "name_raw": name});
                    if let Some(u) = a.attr("href").and_then(|h| absolute(h, base)) {
                        one["url"] = Value::String(u);
                    }
                    Some(one)
                })
                .collect();
            if links.is_empty() {
                from_text(kind, &words()?, base, now)
            } else {
                Some(Value::Array(links))
            }
        }
        FieldKind::Link | FieldKind::Request => {
            let link = std::iter::once(node)
                .chain(node.descendants())
                .find_map(|n| n.attr("href"))
                .and_then(|h| absolute(h, base))?;
            let label = if kind == FieldKind::Link {
                "text"
            } else {
                "name"
            };
            let mut out = Map::new();
            out.insert("url".into(), Value::String(link));
            if let Some(t) = words() {
                out.insert(label.into(), Value::String(t));
            }
            Some(Value::Object(out))
        }
        FieldKind::Int => from_text(kind, &words()?, base, now),
        FieldKind::Media => {
            let mut urls: Vec<Value> = Vec::new();
            for n in std::iter::once(node).chain(node.descendants()) {
                let src = match n.tag() {
                    Some("video" | "audio" | "source" | "track") => n.attr("src"),
                    Some("a") => n.attr("href"),
                    _ => None,
                };
                if let Some(u) = src.and_then(|s| absolute(s, base)) {
                    let one = json!({"url": u});
                    if !urls.contains(&one) {
                        urls.push(one);
                    }
                }
            }
            (!urls.is_empty()).then_some(Value::Array(urls))
        }
        FieldKind::Address => words().map(|t| address_text(&t)),
        FieldKind::Area => words().and_then(|t| area(&Value::String(t))),
        FieldKind::Texts => {
            let lis: Vec<Node<'_>> = node
                .descendants()
                .filter(|n| n.tag() == Some("li"))
                .collect();
            let parts: Vec<Node<'_>> = if lis.is_empty() {
                node.children()
                    .filter(|c| c.kind() == crate::NodeKind::Element)
                    .collect()
            } else {
                lis
            };
            let list: Vec<Value> = parts
                .into_iter()
                .filter_map(|p| {
                    let t = crate::markdown::clean_text(p);
                    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    (!t.is_empty()).then_some(Value::String(t))
                })
                .collect();
            (!list.is_empty()).then_some(Value::Array(list))
        }
    }
}

/// A field's value from a string a query found (`::text`, `::attr()`).
pub fn from_text(kind: FieldKind, text: &str, base: Option<&Url>, now: Civil) -> Option<Value> {
    let v = Value::String(text.to_string());
    let string = |t: Option<String>| t.map(Value::String);
    match kind {
        FieldKind::Text | FieldKind::Html => string(self::text(&v)),
        FieldKind::Url => string(absolute(text, base)),
        FieldKind::Price => string(price_text(text).price),
        FieldKind::Currency => string(price_text(text).currency.or_else(|| currency(&v).currency)),
        FieldKind::CurrencyRaw => string(
            price_text(text)
                .currency_raw
                .or_else(|| currency(&v).currency_raw),
        ),
        FieldKind::Availability => string(availability(&v)),
        FieldKind::Gtin => {
            let mut one = Map::new();
            one.insert("gtin".into(), v);
            gtins(&one)
        }
        FieldKind::Brand => brand(&v),
        FieldKind::Rating => rating(&v),
        FieldKind::Breadcrumbs => None,
        FieldKind::Date => string(iso_date(&v, now)),
        FieldKind::Salary => salary(&v),
        FieldKind::EmploymentType => string(employment_type(&v)),
        FieldKind::Image => image(&v, base),
        FieldKind::Images => images(&v, base),
        FieldKind::Organization => {
            let name = self::text(&v)?;
            Some(json!({"name": name, "name_raw": name}))
        }
        FieldKind::Location => Some(json!({"raw": self::text(&v)?})),
        FieldKind::Authors => {
            let name = self::text(&v)?;
            Some(json!([{"name": name, "name_raw": name}]))
        }
        FieldKind::Link => Some(json!({"url": absolute(text, base)?})),
        FieldKind::Request => Some(json!({"url": absolute(text, base)?})),
        FieldKind::Int => {
            static INT: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| regex::Regex::new(r"\d+").unwrap());
            INT.find(text)?
                .as_str()
                .parse::<i64>()
                .ok()
                .map(Value::from)
        }
        FieldKind::Media => Some(json!([{"url": absolute(text, base)?}])),
        FieldKind::Address => self::text(&v).map(|t| address_text(&t)),
        FieldKind::Area => area(&v),
        FieldKind::Texts => self::text(&v).map(|t| Value::Array(vec![Value::String(t)])),
    }
}

/// A value, or each member of a list.
fn each(v: Option<&Value>) -> Box<dyn Iterator<Item = &Value> + '_> {
    match v {
        Some(Value::Array(list)) => Box::new(list.iter()),
        Some(Value::Null) | None => Box::new(std::iter::empty()),
        Some(one) => Box::new(std::iter::once(one)),
    }
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

fn count(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().replace([',', '.', ' '], "").parse().ok(),
        _ => None,
    }
}

/// A JSON number as decimal digits: `1299`, `12.5`. JSON keeps no
/// trailing zeros, so `12.50` arrives as 12.5; a whole number written as
/// a float (`1299.0`, `1e3`) is written as the whole number.
pub(crate) fn decimal(n: &serde_json::Number) -> Option<String> {
    if n.is_i64() || n.is_u64() {
        return Some(n.to_string());
    }
    let f = n.as_f64()?;
    if !f.is_finite() {
        return None;
    }
    if f.fract() == 0.0 && f.abs() < 1e15 {
        return Some(format!("{}", f as i64));
    }
    // Shortest digits that read back as the same number; Rust never
    // writes an exponent here.
    Some(format!("{f}"))
}

/// A decimal string from a number or numeric text.
fn amount(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => decimal(n),
        Value::String(_) => price_fields(v).price,
        _ => None,
    }
}

pub(crate) fn absolute(url: &str, base: Option<&Url>) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    match base {
        Some(b) => b.join(url).ok().map(String::from),
        None => Url::parse(url)
            .ok()
            .map(String::from)
            .or(Some(url.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Civil {
        Civil::date(2026, 10, 25)
    }

    fn base() -> Url {
        Url::parse("https://shop.example/c/lamps/").unwrap()
    }

    fn price(v: Value) -> (Option<String>, Option<String>, Option<String>) {
        let p = price_fields(&v);
        (p.price, p.currency, p.currency_raw)
    }

    fn s(x: &str) -> Option<String> {
        Some(x.to_string())
    }

    #[test]
    fn prices_keep_their_digits() {
        assert_eq!(price(json!("1.299,00 €")), (s("1299.00"), s("EUR"), s("€")));
        assert_eq!(price(json!(1299)), (s("1299"), None, None));
        assert_eq!(price(json!(12.5)), (s("12.5"), None, None));
        assert_eq!(price(json!("19.99")), (s("19.99"), None, None));
        assert_eq!(price(json!("$12")), (s("12"), None, s("$")));
        assert_eq!(price(json!("USD 12")), (s("12"), s("USD"), s("USD")));
        assert_eq!(price(json!(0)), (s("0"), None, None));
        assert_eq!(price(json!(1299.0)), (s("1299"), None, None));
        // schema.org writes prices with a point and nothing else.
        assert_eq!(price(json!("59.990")), (s("59.990"), None, None));
        assert_eq!(price(json!("1.299")), (s("1.299"), None, None));
        assert_eq!(price(json!(1e3)), (s("1000"), None, None));
        assert_eq!(price(json!(-0.0)), (s("0"), None, None));
        assert_eq!(price(json!("Call for price")), (None, None, None));
        assert_eq!(price(json!(null)), (None, None, None));
    }

    #[test]
    fn currency_codes_and_symbols() {
        let c = |v| {
            let p = currency(&v);
            (p.currency, p.currency_raw)
        };
        assert_eq!(c(json!("EUR")), (s("EUR"), s("EUR")));
        assert_eq!(c(json!("eur")), (s("EUR"), s("eur")));
        assert_eq!(c(json!("£")), (s("GBP"), s("£")));
        assert_eq!(c(json!("$")), (None, s("$")));
        assert_eq!(c(json!("dollars")), (None, s("dollars")));
    }

    #[test]
    fn availability_is_in_or_out_of_stock() {
        for v in [
            "https://schema.org/InStock",
            "http://schema.org/InStock",
            "InStock",
            "LimitedAvailability",
            "PreOrder",
            "BackOrder",
            "In stock",
            "in stock (7 left)",
            "OnlineOnly",
            "InStoreOnly",
        ] {
            assert_eq!(availability(&json!(v)), s("InStock"), "{v}");
        }
        for v in [
            "https://schema.org/OutOfStock",
            "SoldOut",
            "Discontinued",
            "Out of stock",
            "Sold out",
            "Currently unavailable",
        ] {
            assert_eq!(availability(&json!(v)), s("OutOfStock"), "{v}");
        }
        assert_eq!(availability(&json!("ships in 3 days")), None);
        assert_eq!(availability(&json!(3)), None);
    }

    #[test]
    fn gtins_from_any_property_checked() {
        let props = json!({"gtin13": "4006381333931", "gtin": "0-306-40615-2",
                           "gtin12": "000000000000x", "isbn": "978-0-306-40615-7",
                           "issn": "080442957X"});
        assert_eq!(
            gtins(props.as_object().unwrap()),
            Some(json!([
                {"type": "gtin13", "value": "4006381333931"},
                {"type": "isbn10", "value": "0306406152"},
                {"type": "isbn13", "value": "9780306406157"},
                // An ISBN-10 ending in X, as its ISBN-13: the schema's codes are digits.
                {"type": "isbn13", "value": "9780804429573"}
            ]))
        );
        assert_eq!(gtins(json!({"gtin13": "123"}).as_object().unwrap()), None);
    }

    #[test]
    fn brands_from_names_and_things() {
        assert_eq!(brand(&json!("Lumo")), Some(json!({"name": "Lumo"})));
        assert_eq!(
            brand(&json!({"@type": "Brand", "name": " Lumo "})),
            Some(json!({"name": "Lumo"}))
        );
        assert_eq!(
            brand(&json!([{"name": "Lumo"}, "Other"])),
            Some(json!({"name": "Lumo"}))
        );
        assert_eq!(brand(&json!({"@type": "Brand"})), None);
        assert_eq!(brand(&json!("")), None);
    }

    #[test]
    fn ratings_from_things_and_text() {
        assert_eq!(
            rating(
                &json!({"@type": "AggregateRating", "ratingValue": "4.6", "bestRating": 5,
                           "reviewCount": "1,204"})
            ),
            Some(json!({"rating_value": 4.6, "best_rating": 5.0, "review_count": 1204}))
        );
        assert_eq!(
            rating(&json!({"ratingValue": 4, "ratingCount": 12})),
            Some(json!({"rating_value": 4.0, "best_rating": null, "review_count": 12}))
        );
        assert_eq!(
            rating(&json!("3.8 (7 reviews)")),
            Some(json!({"rating_value": 3.8, "best_rating": null, "review_count": 7}))
        );
        assert_eq!(
            rating(&json!("4.5 out of 5 stars")),
            Some(json!({"rating_value": 4.5, "best_rating": 5.0, "review_count": null}))
        );
        assert_eq!(
            rating(&json!("Rated 4,5/5")),
            Some(json!({"rating_value": 4.5, "best_rating": 5.0, "review_count": null}))
        );
        assert_eq!(rating(&json!("no reviews yet")), None);
    }

    #[test]
    fn breadcrumbs_in_position_order_with_absolute_urls() {
        let list = json!({"@type": "BreadcrumbList", "itemListElement": [
            {"@type": "ListItem", "position": 2, "name": "Lamps", "item": "/c/lamps/"},
            {"@type": "ListItem", "position": "1", "item": {"@id": "https://shop.example/", "name": "Home"}},
            {"@type": "ListItem", "position": 3, "name": "Desk lamp"}
        ]});
        assert_eq!(
            breadcrumbs(&list, Some(&base())),
            Some(json!([
                {"name": "Home", "url": "https://shop.example/"},
                {"name": "Lamps", "url": "https://shop.example/c/lamps/"},
                {"name": "Desk lamp", "url": null}
            ]))
        );
        assert_eq!(breadcrumbs(&json!({"itemListElement": []}), None), None);
    }

    #[test]
    fn dates_become_iso_8601() {
        assert_eq!(iso_date(&json!("2026-10-01"), now()), s("2026-10-01"));
        assert_eq!(
            iso_date(&json!("2026-10-01T09:30:00+02:00"), now()),
            s("2026-10-01T09:30:00+02:00")
        );
        assert_eq!(
            iso_date(&json!("2026-10-01T09:30:00Z"), now()),
            s("2026-10-01T09:30:00Z")
        );
        assert_eq!(iso_date(&json!("1 October 2026"), now()), s("2026-10-01"));
        assert_eq!(iso_date(&json!("3 days ago"), now()), s("2026-10-22"));
        assert_eq!(iso_date(&json!("soon"), now()), None);
    }

    #[test]
    fn salaries_from_things_and_text() {
        assert_eq!(
            salary(&json!({"@type": "MonetaryAmount", "currency": "USD",
                           "value": {"@type": "QuantitativeValue", "minValue": 50000,
                                     "maxValue": 70000, "unitText": "YEAR"}})),
            Some(
                json!({"raw": null, "value_min": "50000", "value_max": "70000",
                        "rate_type": "annual", "currency": "USD", "currency_raw": "USD"})
            )
        );
        assert_eq!(
            salary(&json!({"currency": "EUR", "value": {"value": 25, "unitText": "HOUR"}})),
            Some(json!({"raw": null, "value_min": "25", "value_max": "25",
                        "rate_type": "hourly", "currency": "EUR", "currency_raw": "EUR"}))
        );
        assert_eq!(
            salary(&json!("£30,000 - £40,000 a year")),
            Some(
                json!({"raw": "£30,000 - £40,000 a year", "value_min": "30000",
                        "value_max": "40000", "rate_type": "annual", "currency": "GBP",
                        "currency_raw": "£"})
            )
        );
        assert_eq!(
            salary(&json!("$25/hr")),
            Some(
                json!({"raw": "$25/hr", "value_min": "25", "value_max": "25",
                        "rate_type": "hourly", "currency": null, "currency_raw": "$"})
            )
        );
        assert_eq!(salary(&json!("competitive")), None);
    }

    #[test]
    fn employment_types_read_as_words() {
        assert_eq!(employment_type(&json!("FULL_TIME")), s("full-time"));
        assert_eq!(
            employment_type(&json!(["PART_TIME", "CONTRACTOR"])),
            s("part-time, contract")
        );
        assert_eq!(employment_type(&json!("Permanent")), s("Permanent"));
        assert_eq!(employment_type(&json!([])), None);
    }

    #[test]
    fn images_from_strings_and_image_objects() {
        assert_eq!(
            image(&json!("/i/1.jpg"), Some(&base())),
            Some(json!({"url": "https://shop.example/i/1.jpg"}))
        );
        assert_eq!(
            image(
                &json!({"@type": "ImageObject", "contentUrl": "https://cdn.example/2.jpg"}),
                None
            ),
            Some(json!({"url": "https://cdn.example/2.jpg"}))
        );
        assert_eq!(
            images(
                &json!(["/a.jpg", {"url": "/b.jpg"}, "/a.jpg"]),
                Some(&base())
            ),
            Some(
                json!([{"url": "https://shop.example/a.jpg"}, {"url": "https://shop.example/b.jpg"}])
            )
        );
        assert_eq!(image(&json!(""), None), None);
    }

    #[test]
    fn text_is_trimmed_and_html_free() {
        assert_eq!(text(&json!("  Desk   lamp\n")), s("Desk lamp"));
        assert_eq!(
            text(&json!("A <b>bold</b> lamp &amp; shade")),
            s("A bold lamp & shade")
        );
        assert_eq!(text(&json!(42)), s("42"));
        assert_eq!(text(&json!(["first", "second"])), s("first"));
        assert_eq!(text(&json!("  ")), None);
        assert_eq!(text(&json!({"name": "x"})), None);
    }

    fn el(html: &str, kind: FieldKind) -> Option<Value> {
        let doc = crate::Document::parse(html);
        let node = crate::Query::new("#x").unwrap().select(doc.root())[0];
        from_element(kind, node, Some(&base()), now())
    }

    #[test]
    fn fields_from_elements_a_person_picked() {
        // Page text is read as people write it: a German 1.299 is 1299.
        assert_eq!(
            el(r#"<span id=x>1.299 €</span>"#, FieldKind::Price),
            Some(json!("1299"))
        );
        assert_eq!(
            el(r#"<span id=x>1.299</span>"#, FieldKind::Price),
            Some(json!("1299"))
        );
        assert_eq!(
            from_text(FieldKind::Price, "1.299", None, now()),
            Some(json!("1299"))
        );
        assert_eq!(
            el(r#"<span id=x>$9.50 inc. VAT</span>"#, FieldKind::Price),
            Some(json!("9.50"))
        );
        assert_eq!(
            el(r#"<span id=x>9,50 €</span>"#, FieldKind::Currency),
            Some(json!("EUR"))
        );
        assert_eq!(
            el(r#"<span id=x>$9.50</span>"#, FieldKind::CurrencyRaw),
            Some(json!("$"))
        );
        assert_eq!(
            el(r#"<h1 id=x> Desk <b>lamp</b> </h1>"#, FieldKind::Text),
            Some(json!("Desk lamp"))
        );
        assert_eq!(
            el(r#"<a id=x href="/p/2">x</a>"#, FieldKind::Url),
            Some(json!("https://shop.example/p/2"))
        );
        assert_eq!(
            el(r#"<p id=x>Sold out</p>"#, FieldKind::Availability),
            Some(json!("OutOfStock"))
        );
        assert_eq!(
            el(
                r#"<link id=x href="https://schema.org/InStock">"#,
                FieldKind::Availability
            ),
            Some(json!("InStock"))
        );
        assert_eq!(
            el(
                r#"<table><tr><td id=x>EAN 4006381333931</td></tr></table>"#,
                FieldKind::Gtin
            ),
            Some(json!([{"type": "gtin13", "value": "4006381333931"}]))
        );
        assert_eq!(
            el(
                r#"<table><tr><td id=x>4006381333931</td></tr></table>"#,
                FieldKind::Gtin
            ),
            Some(json!([{"type": "gtin13", "value": "4006381333931"}]))
        );
        assert_eq!(
            el(r#"<a id=x><img alt="Lumo"></a>"#, FieldKind::Brand),
            Some(json!({"name": "Lumo"}))
        );
        assert_eq!(
            el(
                r#"<div id=x aria-label="Rated 4.5 out of 5"><i></i></div>"#,
                FieldKind::Rating
            ),
            Some(json!({"rating_value": 4.5, "best_rating": 5.0, "review_count": null}))
        );
        assert_eq!(
            el(
                r#"<ol id=x><li><a href="/">Home</a></li><li><a href="/c/">Lamps</a></li><li>Desk lamp</li></ol>"#,
                FieldKind::Breadcrumbs
            ),
            Some(json!([
                {"name": "Home", "url": "https://shop.example/"},
                {"name": "Lamps", "url": "https://shop.example/c/"},
                {"name": "Desk lamp", "url": null}
            ]))
        );
        assert_eq!(
            el(
                r#"<time id=x datetime="2026-10-01">Oct 1</time>"#,
                FieldKind::Date
            ),
            Some(json!("2026-10-01"))
        );
        assert_eq!(
            el(
                r#"<div id=x><img src="/a.jpg"><img data-src="/b.jpg" src="data:,"></div>"#,
                FieldKind::Images
            ),
            Some(
                json!([{"url": "https://shop.example/a.jpg"}, {"url": "https://shop.example/b.jpg"}])
            )
        );
        assert_eq!(
            el(
                r#"<ul id=x><li>Dimmable</li><li> USB-C </li></ul>"#,
                FieldKind::Texts
            ),
            Some(json!(["Dimmable", "USB-C"]))
        );
        assert_eq!(el(r#"<span id=x></span>"#, FieldKind::Text), None);
    }

    #[test]
    fn weekdays_are_read_from_short_long_and_schema_org_names() {
        assert_eq!(weekday("Mo"), Some(0));
        assert_eq!(weekday("Tues"), Some(1));
        assert_eq!(weekday("Weds."), Some(2));
        assert_eq!(weekday("Thurs"), Some(3));
        assert_eq!(weekday("https://schema.org/Saturday"), Some(5));
        // One letter could be Tuesday or Thursday; a misspelling isn't a day.
        assert_eq!(weekday("T"), None);
        assert_eq!(weekday("Thursd"), None);
        // A range runs on past Sunday into Monday.
        assert_eq!(weekdays("Fr-Mo"), Some(vec![4, 5, 6, 0]));
        assert_eq!(weekdays("Mon – Wed, Sat"), Some(vec![0, 1, 2, 5]));
        assert_eq!(weekdays("Mo, holidays"), None);
        assert_eq!(weekdays(" , "), None);
    }

    #[test]
    fn clock_times_in_twelve_and_twenty_four_hours() {
        assert_eq!(clock("9").as_deref(), Some("09:00:00"));
        assert_eq!(clock("17:30:15").as_deref(), Some("17:30:15"));
        assert_eq!(clock("5.30 pm").as_deref(), Some("17:30:00"));
        assert_eq!(clock("12am").as_deref(), Some("00:00:00"));
        assert_eq!(clock("12 p.m.").as_deref(), Some("12:00:00"));
        // Midnight at the end of a day, and nothing past it.
        assert_eq!(clock("24:00").as_deref(), Some("24:00:00"));
        assert_eq!(clock("24:30"), None);
        assert_eq!(clock("0am"), None);
        assert_eq!(clock("13pm"), None);
        assert_eq!(clock("9:60"), None);
        assert_eq!(clock("9:00:61"), None);
        assert_eq!(clock("noon"), None);
    }

    #[test]
    fn opening_hours_from_specifications_and_text() {
        let spec = json!([
            {"dayOfWeek": ["https://schema.org/Monday", "Tuesday"], "opens": "09:00", "closes": "17:00"},
            // No closing time: left out, not guessed.
            {"dayOfWeek": "Wednesday", "opens": "09:00"},
            {"dayOfWeek": ["Holiday"], "opens": "10:00", "closes": "12:00"}
        ]);
        let hours = opening_hours(&spec).unwrap();
        let days: Vec<&str> = hours
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["day_of_week"].as_str().unwrap())
            .collect();
        assert_eq!(days, ["Monday", "Tuesday"]);
        assert_eq!(hours[0]["closes"], "17:00:00");
        let text = opening_hours(&json!("Mo-Fr 09:00-17:30, Sa 10:00-14:00, Su closed")).unwrap();
        assert_eq!(text.as_array().unwrap().len(), 6);
        assert_eq!(text[5]["day_of_week"], "Saturday");
        assert_eq!(text[5]["opens"], "10:00:00");
        assert_eq!(opening_hours(&json!("by appointment")), None);
        assert_eq!(opening_hours(&json!(null)), None);
    }

    #[test]
    fn a_table_row_of_hours_needs_days_and_two_times() {
        let row = hours_row("Mon - Fri:", "9am to 5.30pm");
        assert_eq!(row.len(), 5);
        assert_eq!(row[0]["opens"], "09:00:00");
        assert_eq!(row[4]["closes"], "17:30:00");
        assert_eq!(row[4]["raw_day_of_week"], "Mon - Fri");
        assert!(hours_row("Bank holidays", "10:00 - 14:00").is_empty());
        assert!(hours_row("Sunday", "Closed").is_empty());
        assert!(hours_row("Sunday", "from 10:00").is_empty());
    }

    #[test]
    fn salaries_from_text_with_their_rate() {
        let sal = |t: &str| salary(&json!(t)).unwrap();
        let year = sal("£30k - £40k a year");
        assert_eq!(
            (year["value_min"].as_str(), year["value_max"].as_str()),
            (Some("30000"), Some("40000"))
        );
        assert_eq!(year["rate_type"], "annual");
        assert_eq!(year["currency"], "GBP");
        assert_eq!(sal("$20 per hour")["rate_type"], "hourly");
        assert_eq!(sal("€150 daily")["rate_type"], "daily");
        assert_eq!(sal("£400/wk")["rate_type"], "weekly");
        assert_eq!(sal("£2,000 pcm")["rate_type"], "monthly");
        // "Posted 3 days ago" says when, not how often.
        assert_eq!(sal("£30,000, posted 3 days ago")["rate_type"], Value::Null);
        assert_eq!(salary(&json!("competitive")), None);
    }

    #[test]
    fn salaries_from_monetary_amounts() {
        let range = salary(&json!({"currency": "USD",
            "value": {"minValue": 50000, "maxValue": 70000, "unitText": "YEAR"}}))
        .unwrap();
        assert_eq!(
            (range["value_min"].as_str(), range["value_max"].as_str()),
            (Some("50000"), Some("70000"))
        );
        assert_eq!(range["rate_type"], "annual");
        assert_eq!(range["currency"], "USD");
        let one = salary(&json!({"value": {"value": 25.5, "unitText": "HOUR"}})).unwrap();
        assert_eq!(
            (one["value_min"].as_str(), one["value_max"].as_str()),
            (Some("25.5"), Some("25.5"))
        );
        let flat = salary(&json!({"value": "18.00", "unitText": "HOUR"})).unwrap();
        assert_eq!(flat["value_min"], "18.00");
        assert_eq!(flat["rate_type"], "hourly");
        assert_eq!(salary(&json!({"value": {"unitText": "YEAR"}})), None);
        assert_eq!(salary(&json!({"currency": "USD"})), None);
        assert_eq!(salary(&json!(40000)), None);
    }

    #[test]
    fn areas_in_metres_feet_and_acres() {
        let area_of = |v: Value| {
            area(&v).map(|a| {
                (
                    a["value"].as_f64().unwrap(),
                    a["unit_code"].as_str().unwrap().to_string(),
                )
            })
        };
        assert_eq!(
            area_of(json!({"value": 120, "unitCode": "MTK"})),
            Some((120.0, "SQMT".into()))
        );
        assert_eq!(
            area_of(json!({"value": "2", "unitText": "acres"})),
            Some((2.0, "ACRE".into()))
        );
        assert_eq!(area_of(json!("1,250 sq ft")), Some((1250.0, "SQFT".into())));
        assert_eq!(area_of(json!("85,5 m²")), Some((85.5, "SQMT".into())));
        assert_eq!(area_of(json!("1.250,5 m2")), Some((1250.5, "SQMT".into())));
        assert_eq!(area_of(json!("1.250 sqm")), Some((1250.0, "SQMT".into())));
        assert_eq!(area_of(json!("0.5 acres")), Some((0.5, "ACRE".into())));
        // Nothing, or a unit it doesn't know, isn't an area.
        assert_eq!(area_of(json!("0 m²")), None);
        assert_eq!(area_of(json!({"value": 3, "unitText": "hectares"})), None);
        assert_eq!(area_of(json!("a big garden")), None);
    }

    #[test]
    fn coordinates_make_an_address_or_join_one() {
        let geo = json!({"latitude": "51,5", "longitude": -0.12});
        let alone = with_geo(None, &geo).unwrap();
        assert_eq!(alone["address_raw"], Value::Null);
        assert_eq!(alone["latitude"], 51.5);
        let street =
            address(&json!({"streetAddress": "1 High St", "addressCountry": {"name": "UK"}}));
        let joined = with_geo(street, &geo).unwrap();
        assert_eq!(joined["address_raw"], "1 High St, UK");
        assert_eq!(joined["longitude"], -0.12);
        // Half a coordinate leaves the address as it was.
        assert_eq!(with_geo(None, &json!({"latitude": 51.5})), None);
        assert_eq!(with_geo(None, &json!("51.5,-0.12")), None);
        assert_eq!(address(&json!({"name": "Shop"})), None);
    }

    #[test]
    fn dates_keep_the_time_and_zone_they_were_given() {
        assert_eq!(
            iso_date(&json!("2026-10-01"), now()).as_deref(),
            Some("2026-10-01")
        );
        assert_eq!(
            iso_date(&json!("2026-10-01T09:30:00Z"), now()).as_deref(),
            Some("2026-10-01T09:30:00Z")
        );
        assert_eq!(
            iso_date(&json!("2026-10-01T09:30:00-05:30"), now()).as_deref(),
            Some("2026-10-01T09:30:00-05:30")
        );
        assert_eq!(
            iso_date(&json!("2026-10-01T09:30:00.25+02:00"), now()).as_deref(),
            Some("2026-10-01T09:30:00.250000+02:00")
        );
        assert_eq!(iso_date(&json!(20261001), now()), None);
    }

    #[test]
    fn json_numbers_as_decimal_digits() {
        let d = |v: Value| decimal(v.as_number().unwrap());
        assert_eq!(d(json!(1299)).as_deref(), Some("1299"));
        assert_eq!(d(json!(u64::MAX)).as_deref(), Some("18446744073709551615"));
        assert_eq!(d(json!(12.5)).as_deref(), Some("12.5"));
        assert_eq!(d(json!(1e3)).as_deref(), Some("1000"));
        // Too big to be a whole number exactly: written as Rust writes it.
        assert_eq!(d(json!(1e20)).as_deref(), Some("100000000000000000000"));
    }
}
