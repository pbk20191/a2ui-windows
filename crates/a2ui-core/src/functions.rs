//! Basic-catalog functions (A2UI v1.0) and the system function `@index`.
//!
//! Formatting is locale-neutral (en-US style) in M1.

use serde_json::{json, Map, Value};

use crate::agent::{self, Block};
use crate::eval::{display, number, truthy, Scope, MAX_DEPTH};
use crate::protocol::BASIC_CATALOG_ID;
use crate::schema::Callers;

/// Calls function `name` with resolved `args`. A function the renderer does not implement goes
/// to the agent (see `route`); `catalog` is the call's own `catalogId`, if any.
pub fn call(name: &str, args: &Map<String, Value>, catalog: Option<&str>, scope: &Scope, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::Null;
    }
    // On a surface, a function runs locally only in a catalog that offers it: the basic
    // catalog, or one that declares it (protocol, "Local Lookup").
    if !name.starts_with('@')
        && let Some(catalogs) = scope.catalogs
    {
        let resolved = catalog.or(scope.catalog).unwrap_or(BASIC_CATALOG_ID);
        if resolved != BASIC_CATALOG_ID && !catalogs.get(resolved).is_some_and(|c| c.function(name).is_some()) {
            return route(name, args, catalog, scope);
        }
    }
    let arg = |key: &str| args.get(key).cloned().unwrap_or(Value::Null);
    let text = |key: &str| display(&arg(key));
    match name {
        "@index" => match scope.index {
            Some(index) => json!(index as f64 + number(&arg("offset")).unwrap_or(0.0)),
            None => {
                scope.fail(
                    "EXPRESSION_ERROR",
                    "@index function can only be evaluated inside a collection template iteration scope.".to_string(),
                );
                Value::Null
            }
        },
        // Template parts never route to the agent: `${...}` cannot name a catalog.
        "formatString" => Value::String(format_string(&text("value"), &scope.local().in_catalog(catalog), depth)),
        "formatNumber" => {
            let Some(value) = number(&arg("value")) else { return Value::Null };
            let decimals = number(&arg("decimals")).map(|d| d as usize).unwrap_or(default_decimals(value));
            let grouping = args.get("grouping").map(|_| truthy(&arg("grouping"))).unwrap_or(true);
            Value::String(format_number(value, decimals, grouping))
        }
        "formatCurrency" => {
            let Some(value) = number(&arg("value")) else { return Value::Null };
            let currency = text("currency");
            let (symbol, minor) = currency_symbol(&currency);
            let decimals = number(&arg("decimals")).map(|d| d as usize).unwrap_or(minor);
            let grouping = args.get("grouping").map(|_| truthy(&arg("grouping"))).unwrap_or(true);
            let digits = format_number(value.abs(), decimals, grouping);
            let sign = if value < 0.0 { "-" } else { "" };
            Value::String(match symbol {
                Some(symbol) => format!("{sign}{symbol}{digits}"),
                None => format!("{sign}{currency} {digits}"),
            })
        }
        // An unreadable or impossible date formats as "".
        "formatDate" => Value::String(match parse_date(&arg("value")) {
            Some(date) => match text("format").as_str() {
                "ISO" => iso_utc(&date),
                "" => format_date(&date, "yyyy-MM-dd"),
                format => format_date(&date, format),
            },
            None => String::new(),
        }),
        "pluralize" => {
            let value = number(&arg("value")).unwrap_or(0.0);
            let category = if value == 0.0 && args.contains_key("zero") {
                "zero"
            } else if value == 1.0 && args.contains_key("one") {
                "one"
            } else if value == 2.0 && args.contains_key("two") {
                "two"
            } else {
                "other"
            };
            Value::String(text(category))
        }
        "required" => {
            let ok = match arg("value") {
                Value::Null => false,
                Value::String(s) => !s.trim().is_empty(),
                Value::Array(a) => !a.is_empty(),
                _ => true,
            };
            validation(ok, "This field is required.")
        }
        "regex" => match crate::regex_subset::test(&text("pattern"), &text("value"), scope.regexes) {
            Ok(ok) => validation(ok, "The value has an invalid format."),
            Err(reason) => {
                scope.fail("EXPRESSION_ERROR", format!("Invalid or unsafe regex pattern ({reason})"));
                Value::Null
            }
        },
        "length" => {
            // Arrays count their elements; null counts as empty.
            let len = match arg("value") {
                Value::Array(items) => items.len(),
                value => display(&value).chars().count(),
            } as f64;
            let min = number(&arg("min"));
            let max = number(&arg("max"));
            let ok = min.is_none_or(|m| len >= m) && max.is_none_or(|m| len <= m);
            validation(ok, "The value has an invalid length.")
        }
        "numeric" => {
            let value = number(&arg("value"));
            let min = number(&arg("min"));
            let max = number(&arg("max"));
            let ok = value.is_some_and(|v| min.is_none_or(|m| v >= m) && max.is_none_or(|m| v <= m));
            validation(ok, "The value must be a number in range.")
        }
        "email" => {
            let value = text("value");
            let ok = regex::Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").unwrap().is_match(&value);
            validation(ok, "Enter a valid email address.")
        }
        "and" | "or" => {
            let Some(items) = args.get("values").and_then(Value::as_array).filter(|items| items.len() >= 2) else {
                scope.fail("EXPRESSION_ERROR", format!("{name} requires at least 2 values"));
                return Value::Null;
            };
            let values: Vec<bool> = items.iter().map(truthy).collect();
            Value::Bool(if name == "and" { values.iter().all(|b| *b) } else { values.iter().any(|b| *b) })
        }
        "not" => Value::Bool(!truthy(&arg("value"))),
        // `openUrl` has a side effect and needs user activation: a renderer runs it from an action
        // (`Document::activate`), and evaluating it anywhere else (a property, a check) is an
        // error. With activation, this only validates the URL.
        "openUrl" => {
            let url = text("url");
            if !scope.activated {
                scope.fail("EXPRESSION_ERROR", "openUrl requires user activation".to_string());
            } else if !url.trim().is_empty() && !url_allowed(&url) {
                scope.fail("EXPRESSION_ERROR", format!("Unsupported URL scheme: {url}"));
            }
            Value::Null
        }
        _ => route(name, args, catalog, scope),
    }
}

/// A function the renderer does not implement: sent to the agent as `callAgentFunction`
/// (protocol, "Fallback to Agent RPC"), unless it is a system function, the evaluation cannot
/// route (a `formatString` template part, no agent channel), or its catalog is not available.
fn route(name: &str, args: &Map<String, Value>, catalog: Option<&str>, scope: &Scope) -> Value {
    if name.starts_with('@') {
        scope.fail("EXPRESSION_ERROR", format!("Unknown system function: {name}"));
        return Value::Null;
    }
    let Some(calls) = scope.agent else {
        scope.fail("EXPRESSION_ERROR", format!("Unknown function: {name}"));
        return Value::Null;
    };
    let Some(catalog) = catalog.or(scope.catalog) else {
        scope.fail("CATALOG_ERROR", format!("{name}: the call names no catalogId and the surface has no default catalog"));
        return Value::Null;
    };
    let Some(declared) = scope.catalogs.and_then(|c| c.get(catalog)) else {
        scope.fail("CATALOG_ERROR", format!("{name}: catalog {catalog} is not available"));
        return Value::Null;
    };
    // A declared function's boundaries apply before it is sent, and its resolved arguments
    // must fit its schema (they are sent with the schema's defaults filled in). A refused call
    // fails: an enclosing function does not run.
    let mut args = Value::Object(args.clone());
    if let Some(function) = declared.function(name) {
        let refused = if function.callers == Callers::AgentOnly {
            Some(format!("{name} may only be called by the agent (allowedCallers: agentOnly)"))
        } else if function.requires_activation && !scope.activated {
            Some(format!("{name} requires user activation"))
        } else {
            declared.check_args(function, &mut args).err().map(|e| format!("Validation failed for function '{name}': {e}"))
        };
        if let Some(message) = refused {
            scope.fail("EXPRESSION_ERROR", message);
            scope.add_block(Block::Failed);
            return Value::Null;
        }
    }
    let call = agent::call_function(name, catalog, args.as_object().unwrap());
    let mut block = Block::None;
    let value = match (scope.activated, scope.action) {
        (true, Some(action)) => calls.borrow_mut().for_action(action, call, &mut block),
        (true, None) => {
            calls.borrow_mut().fire(call);
            block = Block::Pending;
            None
        }
        (false, _) => calls.borrow_mut().reactive(call, scope.fresh, &mut block),
    };
    scope.add_block(block);
    value.unwrap_or(Value::Null)
}

/// Schemes `openUrl` may open: web pages, mail and phone links (as the reference SDKs). Anything
/// else (`javascript:`, `file:`, other apps' protocol handlers) is refused.
pub fn url_allowed(url: &str) -> bool {
    let scheme = url.trim().split_once(':').map(|(s, _)| s.to_ascii_lowercase()).unwrap_or_default();
    matches!(scheme.as_str(), "http" | "https" | "mailto" | "tel")
}

fn validation(valid: bool, message: &str) -> Value {
    if valid {
        json!({ "valid": true })
    } else {
        json!({ "valid": false, "message": message, "severity": "error" })
    }
}

// ---------------------------------------------------------------------------------------------
// formatString: `${/abs/path}`, `${rel/path}`, `${fn(name: value, ...)}`, escape `\${`.

fn format_string(template: &str, scope: &Scope, depth: usize) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && chars.get(i + 1) == Some(&'$') && chars.get(i + 2) == Some(&'{') {
            out.push_str("${");
            i += 3;
        } else if chars[i] == '$' && chars.get(i + 1) == Some(&'{') {
            match matching_brace(&chars, i + 1) {
                Some(end) => {
                    let expr: String = chars[i + 2..end].iter().collect();
                    out.push_str(&display(&eval_expression(expr.trim(), scope, depth + 1)));
                    i = end + 1;
                }
                None => {
                    scope.fail("EXPRESSION_ERROR", format!("Unclosed interpolation in {template:?}"));
                    out.extend(&chars[i..]);
                    break;
                }
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Index of the `}` closing the `{` at `open`, skipping nested braces and quoted strings.
fn matching_brace(chars: &[char], open: usize) -> Option<usize> {
    let mut level = 0;
    let mut quote: Option<char> = None;
    for (i, &c) in chars.iter().enumerate().skip(open) {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '\'' | '"' => quote = Some(c),
                '{' => level += 1,
                '}' => {
                    level -= 1;
                    if level == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            },
        }
    }
    None
}

fn eval_expression(expr: &str, scope: &Scope, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::Null;
    }
    let Some(open) = expr.find('(') else {
        return scope.read(expr);
    };
    if !expr.ends_with(')') {
        return Value::Null;
    }
    let name = expr[..open].trim();
    let mut args = Map::new();
    for part in split_args(&expr[open + 1..expr.len() - 1]) {
        let Some((key, raw)) = part.split_once(':') else { continue };
        args.insert(key.trim().to_string(), literal_arg(raw.trim(), scope, depth));
    }
    call(name, &args, None, scope, depth)
}

/// Splits `a: 1, b: ${f(x: 1, y: 2)}` at top-level commas.
fn split_args(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut level = 0;
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
                current.push(c);
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    current.push(c);
                }
                '{' | '(' => {
                    level += 1;
                    current.push(c);
                }
                '}' | ')' => {
                    level -= 1;
                    current.push(c);
                }
                ',' if level == 0 => parts.push(std::mem::take(&mut current)),
                _ => current.push(c),
            },
        }
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

/// An argument inside a `${…}` call: nested `${…}`, a quoted string, a number, a boolean, or a path.
fn literal_arg(raw: &str, scope: &Scope, depth: usize) -> Value {
    if let Some(inner) = raw.strip_prefix("${").and_then(|r| r.strip_suffix('}')) {
        return eval_expression(inner.trim(), scope, depth + 1);
    }
    for q in ['\'', '"'] {
        if raw.len() >= 2 && raw.starts_with(q) && raw.ends_with(q) {
            return Value::String(raw[1..raw.len() - 1].to_string());
        }
    }
    match raw {
        "true" => return Value::Bool(true),
        "false" => return Value::Bool(false),
        "null" => return Value::Null,
        _ => {}
    }
    if let Ok(n) = raw.parse::<f64>() {
        return json!(n);
    }
    scope.read(raw)
}

// ---------------------------------------------------------------------------------------------
// Numbers and currency.

fn default_decimals(value: f64) -> usize {
    if value.fract() == 0.0 { 0 } else { 2 }
}

pub(crate) fn format_number(value: f64, decimals: usize, grouping: bool) -> String {
    let decimals = decimals.min(10);
    let text = format!("{:.*}", decimals, value.abs());
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (text, None),
    };
    let mut grouped = String::new();
    let digits: Vec<char> = int_part.chars().collect();
    for (i, d) in digits.iter().enumerate() {
        if grouping && i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(*d);
    }
    let sign = if value < 0.0 && text_is_nonzero(&grouped, frac_part.as_deref()) { "-" } else { "" };
    match frac_part {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

fn text_is_nonzero(int_part: &str, frac: Option<&str>) -> bool {
    int_part.chars().chain(frac.unwrap_or("").chars()).any(|c| c.is_ascii_digit() && c != '0')
}

fn currency_symbol(code: &str) -> (Option<&'static str>, usize) {
    match code.to_ascii_uppercase().as_str() {
        "USD" => (Some("$"), 2),
        "EUR" => (Some("€"), 2),
        "GBP" => (Some("£"), 2),
        "JPY" => (Some("¥"), 0),
        "KRW" => (Some("₩"), 0),
        "CNY" => (Some("CN¥"), 2),
        "INR" => (Some("₹"), 2),
        _ => (None, 2),
    }
}

// ---------------------------------------------------------------------------------------------
// Dates: ISO 8601 input (`YYYY-MM-DD[THH:MM[:SS[.fff]]][Z|±hh:mm]`, or epoch milliseconds),
// TR35 pattern subset output. Times are shown as written (no time zone conversion).

#[derive(Debug, PartialEq)]
pub(crate) struct Date {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
    /// UTC offset in minutes, when the value gave one (`Z`, `+09:00`). Patterns format the
    /// wall-clock time as written; only `ISO` converts to UTC.
    offset: Option<i32>,
}

pub(crate) fn parse_date(value: &Value) -> Option<Date> {
    match value {
        Value::Number(n) => {
            let millis = n.as_f64()? as i64;
            let secs = millis.div_euclid(1000);
            let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
            let rem = secs.rem_euclid(86_400) as u32;
            let (hour, minute, second) = (rem / 3600, rem % 3600 / 60, rem % 60);
            let millis = millis.rem_euclid(1000) as u32;
            Some(Date { year, month, day, hour, minute, second, millis, offset: Some(0) })
        }
        Value::String(s) => {
            let s = s.trim();
            let num = |range: std::ops::Range<usize>| s.get(range).and_then(|t| t.parse::<u32>().ok());
            let year: i64 = s.get(0..4)?.parse().ok()?;
            if s.get(4..5)? != "-" || s.get(7..8)? != "-" {
                return None;
            }
            let month = num(5..7)?;
            let day = num(8..10)?;
            let (mut hour, mut minute, mut second, mut millis) = (0, 0, 0, 0);
            let mut rest = s.get(10..)?;
            if let Some(time) = rest.strip_prefix('T').or_else(|| rest.strip_prefix(' ')) {
                let num = |range: std::ops::Range<usize>| time.get(range).and_then(|t| t.parse::<u32>().ok());
                if time.get(2..3) != Some(":") {
                    return None;
                }
                hour = num(0..2)?;
                minute = num(3..5)?;
                rest = time.get(5..)?;
                if let Some(seconds) = rest.strip_prefix(':') {
                    second = seconds.get(0..2)?.parse().ok()?;
                    rest = &seconds[2..];
                    if let Some(fraction) = rest.strip_prefix('.') {
                        let digits = fraction.chars().take_while(char::is_ascii_digit).count();
                        if digits == 0 {
                            return None;
                        }
                        millis = format!("{:0<3}", &fraction[..digits.min(3)]).parse().ok()?;
                        rest = &fraction[digits..];
                    }
                }
            }
            let offset = match rest {
                "" => None,
                "Z" | "z" => Some(0),
                _ => {
                    let sign = match rest.get(0..1)? {
                        "+" => 1,
                        "-" => -1,
                        _ => return None,
                    };
                    let hours: i32 = rest.get(1..3)?.parse().ok()?;
                    let minutes = rest.get(3..)?.trim_start_matches(':');
                    let minutes: i32 = if minutes.is_empty() { 0 } else { minutes.parse().ok()? };
                    Some(sign * (hours * 60 + minutes))
                }
            };
            if !(1..=12).contains(&month)
                || day < 1
                || day > days_in_month(year, month)
                || hour > 23
                || minute > 59
                || second > 59
            {
                return None;
            }
            Some(Date { year, month, day, hour, minute, second, millis, offset })
        }
        _ => None,
    }
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// (year, month, day) → days since 1970-01-01. Howard Hinnant's algorithm.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (i64::from(month) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `formatDate` with format `ISO`: the UTC instant as `YYYY-MM-DDTHH:mm:ss.sssZ`, like
/// JavaScript's `toISOString` (a value without an offset is read as UTC).
fn iso_utc(date: &Date) -> String {
    let seconds = days_from_civil(date.year, date.month, date.day) * 86_400
        + i64::from(date.hour * 3600 + date.minute * 60 + date.second)
        - i64::from(date.offset.unwrap_or(0)) * 60;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let rem = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        date.millis
    )
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's algorithm.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

fn weekday(date: &Date) -> usize {
    // Sakamoto's method, 0 = Sunday.
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if date.month < 3 { date.year - 1 } else { date.year };
    ((y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + T[date.month as usize - 1] + date.day as i64)
        .rem_euclid(7)) as usize
}

pub(crate) fn format_date(date: &Date, pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // Quoted literal; '' is a single quote.
            let mut j = i + 1;
            if chars.get(j) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            while j < chars.len() && chars[j] != '\'' {
                out.push(chars[j]);
                j += 1;
            }
            i = j + 1;
            continue;
        }
        let mut n = 1;
        while chars.get(i + n) == Some(&c) {
            n += 1;
        }
        let hour12 = if date.hour.is_multiple_of(12) { 12 } else { date.hour % 12 };
        match (c, n) {
            ('y', 2) => out.push_str(&format!("{:02}", date.year.rem_euclid(100))),
            ('y', _) => out.push_str(&date.year.to_string()),
            ('M', 1) => out.push_str(&date.month.to_string()),
            ('M', 2) => out.push_str(&format!("{:02}", date.month)),
            ('M', 3) => out.push_str(&MONTHS[date.month as usize - 1][..3]),
            ('M', _) => out.push_str(MONTHS[date.month as usize - 1]),
            ('d', 1) => out.push_str(&date.day.to_string()),
            ('d', _) => out.push_str(&format!("{:02}", date.day)),
            ('E', 1..=3) => out.push_str(&WEEKDAYS[weekday(date)][..3]),
            ('E', _) => out.push_str(WEEKDAYS[weekday(date)]),
            ('H', 1) => out.push_str(&date.hour.to_string()),
            ('H', _) => out.push_str(&format!("{:02}", date.hour)),
            ('h', 1) => out.push_str(&hour12.to_string()),
            ('h', _) => out.push_str(&format!("{hour12:02}")),
            ('m', 1) => out.push_str(&date.minute.to_string()),
            ('m', _) => out.push_str(&format!("{:02}", date.minute)),
            ('s', 1) => out.push_str(&date.second.to_string()),
            ('s', _) => out.push_str(&format!("{:02}", date.second)),
            ('a', _) => out.push_str(if date.hour < 12 { "AM" } else { "PM" }),
            _ => (0..n).for_each(|_| out.push(c)),
        }
        i += n;
    }
    out
}
