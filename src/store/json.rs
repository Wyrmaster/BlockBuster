//! A minimal JSON value, writer and parser for the small store files (no serde dependency).

use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
  Null,
  Bool(bool),
  Num(f64),
  Str(String),
  Arr(Vec<Json>),
  Obj(Vec<(String, Json)>),
}

impl Json {
  pub fn get(&self, key: &str) -> Option<&Json> {
    match self {
      Json::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
      _ => None,
    }
  }

  pub fn as_f64(&self) -> Option<f64> {
    match self {
      Json::Num(n) => Some(*n),
      _ => None,
    }
  }

  pub fn as_str(&self) -> Option<&str> {
    match self {
      Json::Str(s) => Some(s),
      _ => None,
    }
  }

  pub fn as_array(&self) -> Option<&[Json]> {
    match self {
      Json::Arr(items) => Some(items),
      _ => None,
    }
  }

  pub fn to_json_string(&self) -> String {
    let mut out = String::new();
    self.write_to(&mut out);
    out
  }

  fn write_to(&self, out: &mut String) {
    match self {
      Json::Null => out.push_str("null"),
      Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
      Json::Num(n) => write_number(*n, out),
      Json::Str(s) => write_string(s, out),
      Json::Arr(items) => write_list(out, '[', ']', items, |item, o| item.write_to(o)),
      Json::Obj(members) => write_list(out, '{', '}', members, |(k, v), o| {
        write_string(k, o);
        o.push(':');
        v.write_to(o);
      }),
    }
  }
}

fn write_number(n: f64, out: &mut String) {
  if n.is_finite() {
    let _ = write!(out, "{n}");
  } else {
    out.push_str("null");
  }
}

fn write_list<T>(
  out: &mut String,
  open: char,
  close: char,
  items: &[T],
  each: impl Fn(&T, &mut String),
) {
  out.push(open);
  for (i, item) in items.iter().enumerate() {
    if i > 0 {
      out.push(',');
    }
    each(item, out);
  }
  out.push(close);
}

fn write_string(s: &str, out: &mut String) {
  out.push('"');
  for c in s.chars() {
    match c {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      c if (c as u32) < 0x20 => {
        let _ = write!(out, "\\u{:04x}", c as u32);
      }
      c => out.push(c),
    }
  }
  out.push('"');
}

/// Parses one JSON document; `None` for anything malformed (also trailing garbage and more than 32 nesting levels).
/// Lenient on purpose: numbers accept any run of `0-9 + - . e E` that Rust parses as `f64` (so `+1` and `.5`), and raw
/// control characters inside strings are accepted. The store files are written by us, so strictness buys nothing.
pub fn parse(text: &str) -> Option<Json> {
  let mut parser = Parser {
    bytes: text.as_bytes(),
    pos: 0,
    depth: 0,
  };
  let value = parser.value()?;
  parser.skip_ws();
  (parser.pos == parser.bytes.len()).then_some(value)
}

const MAX_DEPTH: usize = 32;

struct Parser<'a> {
  bytes: &'a [u8],
  pos: usize,
  depth: usize,
}

impl Parser<'_> {
  fn skip_ws(&mut self) {
    while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
      self.pos += 1;
    }
  }

  fn peek(&self) -> Option<u8> {
    self.bytes.get(self.pos).copied()
  }

  fn eat(&mut self, byte: u8) -> Option<()> {
    (self.peek() == Some(byte)).then(|| self.pos += 1)
  }

  fn literal(&mut self, word: &str, value: Json) -> Option<Json> {
    let end = self.pos + word.len();
    if self.bytes.get(self.pos..end)? == word.as_bytes() {
      self.pos = end;
      return Some(value);
    }
    None
  }

  fn value(&mut self) -> Option<Json> {
    self.skip_ws();
    match self.peek()? {
      b'n' => self.literal("null", Json::Null),
      b't' => self.literal("true", Json::Bool(true)),
      b'f' => self.literal("false", Json::Bool(false)),
      b'"' => self.string().map(Json::Str),
      b'[' => self.nested(Self::array),
      b'{' => self.nested(Self::object),
      _ => self.number(),
    }
  }

  fn nested(&mut self, parse: fn(&mut Self) -> Option<Json>) -> Option<Json> {
    if self.depth >= MAX_DEPTH {
      return None;
    }
    self.depth += 1;
    let result = parse(self);
    self.depth -= 1;
    result
  }

  fn number(&mut self) -> Option<Json> {
    let start = self.pos;
    while matches!(
      self.peek(),
      Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
    ) {
      self.pos += 1;
    }
    let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
    text
      .parse::<f64>()
      .ok()
      .filter(|n| n.is_finite())
      .map(Json::Num)
  }

  fn array(&mut self) -> Option<Json> {
    self.eat(b'[')?;
    let mut items = Vec::new();
    self.skip_ws();
    if self.eat(b']').is_some() {
      return Some(Json::Arr(items));
    }
    loop {
      items.push(self.value()?);
      if !self.separator(b']')? {
        return Some(Json::Arr(items));
      }
    }
  }

  fn object(&mut self) -> Option<Json> {
    self.eat(b'{')?;
    let mut members = Vec::new();
    self.skip_ws();
    if self.eat(b'}').is_some() {
      return Some(Json::Obj(members));
    }
    loop {
      self.skip_ws();
      let key = self.string()?;
      self.skip_ws();
      self.eat(b':')?;
      members.push((key, self.value()?));
      if !self.separator(b'}')? {
        return Some(Json::Obj(members));
      }
    }
  }

  /// After an element: `Some(true)` on a comma, `Some(false)` on the closing byte, `None` otherwise.
  fn separator(&mut self, close: u8) -> Option<bool> {
    self.skip_ws();
    match self.peek()? {
      b',' => {
        self.pos += 1;
        Some(true)
      }
      c if c == close => {
        self.pos += 1;
        Some(false)
      }
      _ => None,
    }
  }

  fn string(&mut self) -> Option<String> {
    self.eat(b'"')?;
    let mut out = String::new();
    loop {
      let start = self.pos;
      while !matches!(self.peek()?, b'"' | b'\\') {
        self.pos += 1;
      }
      out.push_str(std::str::from_utf8(&self.bytes[start..self.pos]).ok()?);
      if self.peek()? == b'"' {
        self.pos += 1;
        return Some(out);
      }
      self.pos += 1;
      out.push(self.escape()?);
    }
  }

  fn escape(&mut self) -> Option<char> {
    let c = self.peek()?;
    self.pos += 1;
    if c == b'u' {
      return self.unicode();
    }
    const SIMPLE: [(u8, char); 8] = [
      (b'"', '"'),
      (b'\\', '\\'),
      (b'/', '/'),
      (b'n', '\n'),
      (b'r', '\r'),
      (b't', '\t'),
      (b'b', '\u{8}'),
      (b'f', '\u{c}'),
    ];
    SIMPLE
      .iter()
      .find(|(key, _)| *key == c)
      .map(|(_, value)| *value)
  }

  fn hex4(&mut self) -> Option<u32> {
    let digits = self.bytes.get(self.pos..self.pos + 4)?;
    let value = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    self.pos += 4;
    Some(value)
  }

  fn unicode(&mut self) -> Option<char> {
    let first = self.hex4()?;
    if !(0xD800..0xDC00).contains(&first) {
      return char::from_u32(first);
    }
    // High surrogate: a low surrogate escape has to follow.
    self.eat(b'\\')?;
    self.eat(b'u')?;
    let second = self.hex4()?;
    if !(0xDC00..0xE000).contains(&second) {
      return None;
    }
    char::from_u32(0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn round_trips_values() {
    let value = Json::Obj(vec![
      (
        "a".into(),
        Json::Arr(vec![Json::Num(1.5), Json::Null, Json::Bool(true)]),
      ),
      ("path".into(), Json::Str("/x/\"q\"\\\n\t\u{1}é😀".into())),
    ]);
    assert_eq!(parse(&value.to_json_string()), Some(value));
  }

  #[test]
  fn parses_unicode_escapes_and_whitespace() {
    assert_eq!(
      parse(" [ \"\\u00e9\\ud83d\\ude00\" ] "),
      Some(Json::Arr(vec![Json::Str("é😀".into())]))
    );
  }

  #[test]
  fn rejects_malformed_input() {
    for text in [
      "",
      "{",
      "[1,]",
      "{\"a\"}",
      "\"abc",
      "[1] x",
      "nul",
      "\"\\ud83d\"",
      "{\"a\":1,}",
      "1e999",
    ] {
      assert_eq!(parse(text), None, "{text}");
    }
  }

  #[test]
  fn rejects_deep_nesting_without_overflow() {
    let text = "[".repeat(10_000);
    assert_eq!(parse(&text), None);
  }

  #[test]
  fn rejects_lone_surrogates() {
    assert_eq!(parse("\"\\ude00\""), None);
    assert_eq!(parse("\"\\ud83dA\""), None);
  }

  #[test]
  fn nesting_limit_is_32_levels() {
    let nested = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(parse(&nested(32)).is_some());
    assert_eq!(parse(&nested(33)), None);
  }

  #[test]
  fn is_lenient_about_numbers_and_control_characters() {
    assert_eq!(parse("+1"), Some(Json::Num(1.0)));
    assert_eq!(parse("\"a\tb\""), Some(Json::Str("a\tb".into())));
  }

  #[test]
  fn non_finite_numbers_are_written_as_null() {
    assert_eq!(Json::Num(f64::NAN).to_json_string(), "null");
  }
}
