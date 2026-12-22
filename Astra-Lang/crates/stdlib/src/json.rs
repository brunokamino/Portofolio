//! Strict, bounded JSON codec. Original implementation; no external dependencies.
pub const MAX_BYTES: usize = 1_048_576;
pub const MAX_DEPTH: usize = 64;
pub const MAX_NODES: usize = 100_000;

#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    nodes: usize,
    limited: bool,
}
impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }
    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.at += 1;
        }
    }
    fn take(&mut self, ch: u8) -> bool {
        if self.peek() == Some(ch) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn err(&self, what: &str) -> String {
        format!("JSON error at byte {}: {what}", self.at)
    }
    fn expect(&mut self, ch: u8) -> Result<(), String> {
        if self.take(ch) {
            Ok(())
        } else {
            Err(self.err(&format!("expected '{}'", ch as char)))
        }
    }
    fn literal(&mut self, token: &str, value: Json) -> Result<Json, String> {
        if self.text[self.at..].starts_with(token) {
            self.at += token.len();
            Ok(value)
        } else {
            Err(self.err("invalid literal"))
        }
    }
    fn hex4(&mut self) -> Result<u16, String> {
        let mut code = 0u16;
        for _ in 0..4 {
            let value = match self.peek() {
                Some(b @ b'0'..=b'9') => b - b'0',
                Some(b @ b'a'..=b'f') => b - b'a' + 10,
                Some(b @ b'A'..=b'F') => b - b'A' + 10,
                _ => return Err(self.err("invalid Unicode escape")),
            };
            self.at += 1;
            code = code * 16 + u16::from(value);
        }
        Ok(code)
    }
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let escape = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let high = self.hex4()?;
                            let scalar = if (0xd800..=0xdbff).contains(&high) {
                                self.expect(b'\\')?;
                                self.expect(b'u')?;
                                let low = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&low) {
                                    return Err(self.err("invalid surrogate pair"));
                                }
                                0x10000
                                    + ((u32::from(high) - 0xd800) << 10)
                                    + (u32::from(low) - 0xdc00)
                            } else {
                                u32::from(high)
                            };
                            out.push(
                                char::from_u32(scalar)
                                    .ok_or_else(|| self.err("invalid Unicode scalar"))?,
                            );
                        }
                        _ => return Err(self.err("invalid string escape")),
                    }
                }
                Some(0..=31) => return Err(self.err("unescaped control character")),
                Some(_) => {
                    let ch = self.text[self.at..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.err("invalid UTF-8 boundary"))?;
                    self.at += ch.len_utf8();
                    out.push(ch);
                }
                None => return Err(self.err("unterminated string")),
            }
        }
    }
    fn digits(&mut self) -> Result<(), String> {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        if self.at == start {
            Err(self.err("expected digit"))
        } else {
            Ok(())
        }
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        self.take(b'-');
        if self.take(b'0') {
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("leading zero"));
            }
        } else {
            self.digits()?;
        }
        let mut floating = false;
        if self.take(b'.') {
            floating = true;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            floating = true;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        let token = &self.text[start..self.at];
        if floating {
            let number: f64 = token.parse().map_err(|_| self.err("invalid float"))?;
            if !number.is_finite() {
                return Err(self.err("non-finite float"));
            }
            Ok(Json::Float(number))
        } else {
            token
                .parse::<i64>()
                .map(Json::Int)
                .map_err(|_| self.err("integer overflow (i64)"))
        }
    }
    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            self.limited = true;
            return Err(self.err("JSON nesting limit exceeded"));
        }
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            self.limited = true;
            return Err(self.err("JSON node limit exceeded"));
        }
        self.ws();
        match self.peek() {
            Some(b'n') => self.literal("null", Json::Null),
            Some(b't') => self.literal("true", Json::Bool(true)),
            Some(b'f') => self.literal("false", Json::Bool(false)),
            Some(b'"') => self.string().map(Json::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[') => {
                self.at += 1;
                self.ws();
                let mut data = Vec::new();
                if self.take(b']') {
                    return Ok(Json::Array(data));
                }
                loop {
                    data.push(self.value(depth + 1)?);
                    self.ws();
                    if self.take(b']') {
                        return Ok(Json::Array(data));
                    }
                    self.expect(b',')?;
                }
            }
            Some(b'{') => {
                self.at += 1;
                self.ws();
                let mut data = Vec::new();
                if self.take(b'}') {
                    return Ok(Json::Object(data));
                }
                loop {
                    self.ws();
                    let key = self.string()?;
                    self.ws();
                    self.expect(b':')?;
                    let value = self.value(depth + 1)?;
                    data.push((key, value));
                    self.ws();
                    if self.take(b'}') {
                        return Ok(Json::Object(data));
                    }
                    self.expect(b',')?;
                }
            }
            _ => Err(self.err("expected JSON value")),
        }
    }
}
pub fn loads(text: &str) -> Result<Json, String> {
    decode(text).map_err(|error| match error {
        DecodeError::Limit(message) | DecodeError::Syntax(message) => message,
    })
}

#[derive(Debug)]
pub enum DecodeError {
    Limit(String),
    Syntax(String),
}

pub fn decode(text: &str) -> Result<Json, DecodeError> {
    if text.len() > MAX_BYTES {
        return Err(DecodeError::Limit("JSON byte limit exceeded".into()));
    }
    let mut parser = Parser {
        text,
        at: 0,
        nodes: 0,
        limited: false,
    };
    let value = parser.value(0).map_err(|message| {
        if parser.limited {
            DecodeError::Limit(message)
        } else {
            DecodeError::Syntax(message)
        }
    })?;
    parser.ws();
    if parser.at == text.len() {
        Ok(value)
    } else {
        Err(DecodeError::Syntax(parser.err("trailing data")))
    }
}
struct Encoder {
    out: String,
    nodes: usize,
}
impl Encoder {
    fn push(&mut self, s: &str) -> Result<(), String> {
        if self.out.len().saturating_add(s.len()) > MAX_BYTES {
            return Err("JSON byte limit exceeded".into());
        }
        self.out.push_str(s);
        Ok(())
    }
    fn string(&mut self, s: &str) -> Result<(), String> {
        self.push("\"")?;
        for ch in s.chars() {
            match ch {
                '"' => self.push("\\\"")?,
                '\\' => self.push("\\\\")?,
                '\n' => self.push("\\n")?,
                '\r' => self.push("\\r")?,
                '\t' => self.push("\\t")?,
                '\u{8}' => self.push("\\b")?,
                '\u{c}' => self.push("\\f")?,
                ch if ch < '\u{20}' => self.push(&format!("\\u{:04x}", ch as u32))?,
                ch => self.push(ch.encode_utf8(&mut [0; 4]))?,
            }
        }
        self.push("\"")
    }
    fn value(&mut self, v: &Json, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("JSON nesting limit exceeded".into());
        }
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err("JSON node limit exceeded".into());
        }
        match v {
            Json::Null => self.push("null"),
            Json::Bool(b) => self.push(if *b { "true" } else { "false" }),
            Json::Int(n) => self.push(&n.to_string()),
            Json::Float(f) => {
                if !f.is_finite() {
                    return Err("JSON non-finite float".into());
                }
                let mut s = f.to_string();
                if !s.contains('.') && !s.contains('e') && !s.contains('E') {
                    s.push_str(".0");
                }
                self.push(&s)
            }
            Json::String(s) => self.string(s),
            Json::Array(values) => {
                self.push("[")?;
                for (i, value) in values.iter().enumerate() {
                    if i > 0 {
                        self.push(",")?;
                    }
                    self.value(value, depth + 1)?;
                }
                self.push("]")
            }
            Json::Object(entries) => {
                self.push("{")?;
                for (i, (key, value)) in entries.iter().enumerate() {
                    if i > 0 {
                        self.push(",")?;
                    }
                    self.string(key)?;
                    self.push(":")?;
                    self.value(value, depth + 1)?;
                }
                self.push("}")
            }
        }
    }
}
pub fn dumps(value: &Json) -> Result<String, String> {
    let mut writer = Encoder {
        out: String::new(),
        nodes: 0,
    };
    writer.value(value, 0)?;
    Ok(writer.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_json_grammar_and_unicode() {
        let value = loads(r#"{"emoji":"\uD83D\uDE03","x":[true,null,-2,1e2]}"#).unwrap();
        let text = dumps(&value).unwrap();
        assert_eq!(loads(&text).unwrap(), value);
        assert!(text.contains("😃"));
        for bad in [
            "01",
            "[1,]",
            "{\"x\":1,}",
            "NaN",
            "1e",
            "\"\\uD800\"",
            "9223372036854775808",
            "1e400",
            "null false",
        ] {
            assert!(loads(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn json_limits() {
        assert!(loads(&"[".repeat(MAX_DEPTH + 2))
            .unwrap_err()
            .contains("nesting"));
        assert!(loads(&" ".repeat(MAX_BYTES + 1))
            .unwrap_err()
            .contains("byte limit"));
        assert!(dumps(&Json::String("a".repeat(MAX_BYTES)))
            .unwrap_err()
            .contains("byte limit"));
    }
}
