//! Reads small design files strictly, and writes numbers the way the Python reference writes them.
//!
//! A repeated field, a value that is not a number or a stray byte is refused instead of being guessed at.

/// A JSON value. Objects keep their order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A whole number, with its digits.
    Int(String),
    /// Any other number, also NaN and the infinities that JavaScript writes.
    Float(f64),
    /// Text.
    Text(String),
    /// A list.
    List(Vec<Json>),
    /// Fields in order. No name appears twice.
    Object(Vec<(String, Json)>),
}

/// Why a file cannot be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// Not valid JSON.
    Damaged,
    /// A name appears twice in one object.
    Repeated,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

const DEEPEST: usize = 200;

/// Read one JSON value that fills the whole text.
pub fn read(text: &str) -> Result<Json, Fault> {
    let mut r = Reader {
        text: text.as_bytes(),
        at: 0,
    };
    let value = r.value(0)?;
    r.space();
    if r.at == r.text.len() {
        Ok(value)
    } else {
        Err(Fault::Damaged)
    }
}

impl Reader<'_> {
    fn space(&mut self) {
        while self
            .peek()
            .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        {
            self.at += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }
    fn take(&mut self, word: &str) -> bool {
        let found = self.text[self.at..].starts_with(word.as_bytes());
        if found {
            self.at += word.len();
        }
        found
    }
    fn value(&mut self, depth: usize) -> Result<Json, Fault> {
        if depth > DEEPEST {
            return Err(Fault::Damaged);
        }
        self.space();
        for (word, value) in [
            ("null", Json::Null),
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
            ("NaN", Json::Float(f64::NAN)),
            ("Infinity", Json::Float(f64::INFINITY)),
            ("-Infinity", Json::Float(f64::NEG_INFINITY)),
        ] {
            if self.take(word) {
                return Ok(value);
            }
        }
        match self.peek() {
            Some(b'"') => Ok(Json::Text(self.text()?)),
            Some(b'[') => {
                self.at += 1;
                let mut out = Vec::new();
                self.space();
                if self.take("]") {
                    return Ok(Json::List(out));
                }
                loop {
                    out.push(self.value(depth + 1)?);
                    self.space();
                    if self.take("]") {
                        return Ok(Json::List(out));
                    }
                    if !self.take(",") {
                        return Err(Fault::Damaged);
                    }
                }
            }
            Some(b'{') => {
                self.at += 1;
                let mut out: Vec<(String, Json)> = Vec::new();
                self.space();
                if self.take("}") {
                    return Ok(Json::Object(out));
                }
                loop {
                    self.space();
                    if self.peek() != Some(b'"') {
                        return Err(Fault::Damaged);
                    }
                    let name = self.text()?;
                    self.space();
                    if !self.take(":") {
                        return Err(Fault::Damaged);
                    }
                    let value = self.value(depth + 1)?;
                    out.push((name, value));
                    self.space();
                    if self.take("}") {
                        break;
                    }
                    if !self.take(",") {
                        return Err(Fault::Damaged);
                    }
                }
                let twice = |(i, (name, _)): (usize, &(String, Json))| {
                    out[..i].iter().any(|(other, _)| other == name)
                };
                if out.iter().enumerate().any(twice) {
                    return Err(Fault::Repeated);
                }
                Ok(Json::Object(out))
            }
            _ => self.number(),
        }
    }
    fn digits(&mut self) -> usize {
        let start = self.at;
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.at += 1;
        }
        self.at - start
    }
    fn number(&mut self) -> Result<Json, Fault> {
        let start = self.at;
        self.take("-");
        let zero = self.peek() == Some(b'0');
        if zero {
            self.at += 1;
        } else if self.digits() == 0 {
            return Err(Fault::Damaged);
        }
        let mut whole = true;
        // An unfinished fraction or exponent is left over, and the caller then finds a stray byte.
        for lead in [&b"."[..], b"eE"] {
            let before = self.at;
            if self.peek().is_some_and(|b| lead.contains(&b)) {
                self.at += 1;
                if lead.len() == 2 && !self.take("+") {
                    self.take("-");
                }
                if self.digits() == 0 {
                    self.at = before;
                } else {
                    whole = false;
                }
            }
        }
        let text = String::from_utf8_lossy(&self.text[start..self.at]).into_owned();
        if whole {
            return Ok(Json::Int(if text == "-0" { "0".into() } else { text }));
        }
        text.parse().map(Json::Float).map_err(|_| Fault::Damaged)
    }
    fn hex(&mut self) -> Result<u32, Fault> {
        let digits = self.text.get(self.at..self.at + 4).ok_or(Fault::Damaged)?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err(Fault::Damaged);
        }
        self.at += 4;
        Ok(digits
            .iter()
            .fold(0, |n, b| n * 16 + (*b as char).to_digit(16).unwrap_or(0)))
    }
    fn text(&mut self) -> Result<String, Fault> {
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let b = self.peek().ok_or(Fault::Damaged)?;
            self.at += 1;
            match b {
                b'"' => return String::from_utf8(out).map_err(|_| Fault::Damaged),
                0..0x20 => return Err(Fault::Damaged),
                b'\\' => {
                    let e = self.peek().ok_or(Fault::Damaged)?;
                    self.at += 1;
                    out.push(match e {
                        b'"' | b'\\' | b'/' => e,
                        b'b' => 8,
                        b'f' => 12,
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'u' => {
                            let mut code = self.hex()?;
                            if (0xd800..0xdc00).contains(&code) && self.take("\\u") {
                                let low = self.hex()?;
                                if !(0xdc00..0xe000).contains(&low) {
                                    return Err(Fault::Damaged);
                                }
                                code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                            }
                            let c = char::from_u32(code).ok_or(Fault::Damaged)?;
                            out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
                            continue;
                        }
                        _ => return Err(Fault::Damaged),
                    });
                }
                _ => out.push(b),
            }
        }
    }
}

impl Json {
    /// The value of a field, when this is an object with exactly these fields.
    pub fn exactly<const N: usize>(&self, names: [&str; N]) -> Option<[&Json; N]> {
        let Json::Object(fields) = self else {
            return None;
        };
        if fields.len() != N {
            return None;
        }
        let found: Vec<_> = names
            .iter()
            .filter_map(|n| fields.iter().find(|(name, _)| name == n).map(|(_, v)| v))
            .collect();
        found.try_into().ok()
    }
    /// The text, when this is text.
    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Text(t) => Some(t),
            _ => None,
        }
    }
    /// A finite number, whole or not.
    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Int(t) => t.parse().ok(),
            Json::Float(v) => Some(*v),
            _ => None,
        }
        .filter(|v| v.is_finite())
    }
}

/// Text as JSON with plain letters only.
pub fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            '\u{8}' => out += "\\b",
            '\u{c}' => out += "\\f",
            ' '..='~' => out.push(c),
            _ => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out += &format!("\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
    out
}

/// The shortest digits that give the same number back, always with a decimal point.
pub fn decimal(v: f64) -> String {
    let text = format!("{v:?}");
    match text.split_once('e') {
        Some((digits, power)) => {
            let (sign, power) = match power.strip_prefix('-') {
                Some(p) => ('-', p),
                None => ('+', power),
            };
            format!("{digits}e{sign}{power:0>2}")
        }
        None => text,
    }
}

/// Up to six digits, without zeros at the end.
pub fn short(v: f64) -> String {
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let text = format!("{v:.5e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let trim = |t: &str| {
        if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            t.to_owned()
        }
    };
    if (-4..6).contains(&power) {
        trim(&format!("{v:.*}", (5 - power) as usize))
    } else {
        let sign = if power < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(digits), power.abs())
    }
}

/// Rounded to two decimals, with exact halves going to the even digit.
pub fn round2(v: f64) -> f64 {
    format!("{v:.2}").parse().unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_json() {
        let v = read(" {\"a\": [1, -0, 2.50, 1e3, NaN], \"b\": \"\\u00e9\\ud83d\\ude00/\\n\"} ")
            .unwrap();
        let [a, b] = v.exactly(["a", "b"]).unwrap();
        assert_eq!(b.text(), Some("\u{e9}\u{1f600}/\n"));
        let Json::List(a) = a else { panic!() };
        assert_eq!(a[..2], [Json::Int("1".into()), Json::Int("0".into())]);
        assert_eq!(a[2].number(), Some(2.5));
        assert_eq!(a[4].number(), None);
        assert_eq!(read("{\"a\":1,\"a\":2}"), Err(Fault::Repeated));
        assert_eq!(read("[{\"a\":1,\"a\":2}, oops"), Err(Fault::Repeated));
        for bad in [
            "",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "01",
            "1.",
            "+1",
            ".5",
            "1e",
            "\"\u{1}\"",
            "\"\\x\"",
            "\"\\ud800\"",
            "1 2",
            "{'a':1}",
            "\u{feff}{}",
            "nul",
        ] {
            assert_eq!(read(bad), Err(Fault::Damaged), "{bad:?}");
        }
        assert_eq!(read(&"[".repeat(100_000)), Err(Fault::Damaged));
    }

    #[test]
    fn numbers_look_like_the_reference() {
        for (v, text) in [
            (12.0, "12"),
            (3.2, "3.2"),
            (0.0, "0"),
            (6.83, "6.83"),
            (1234567.0, "1.23457e+06"),
            (0.00001234, "1.234e-05"),
            (-3.0, "-3"),
            (100000.0, "100000"),
            (0.1 + 0.2, "0.3"),
            (999999.5, "1e+06"),
        ] {
            assert_eq!(short(v), text);
        }
        for (v, text) in [
            (7.0, "7.0"),
            (0.01, "0.01"),
            (-0.0, "-0.0"),
            (1e16, "1e+16"),
            (1e-7, "1e-07"),
            (1.5e300, "1.5e+300"),
        ] {
            assert_eq!(decimal(v), text);
        }
        assert_eq!(
            [0.125, 2.675, 0.375, -1.005].map(round2),
            [0.12, 2.67, 0.38, -1.0]
        );
        assert_eq!(
            quoted("a\"\u{e9}\u{1f600}\u{7f}"),
            "\"a\\\"\\u00e9\\ud83d\\ude00\\u007f\""
        );
    }
}
