//! Incremental format and optional CSV/TSV structural checks. No execution or rewriting.
use crate::{R, ext, nested_magic, profile::Rule};
use serde_json::{Value, json};

pub struct Format {
    name: String,
    prefix: Vec<u8>,
    utf_tail: Vec<u8>,
    is_text: bool,
    csv: Option<Csv>,
}
impl Format {
    pub fn new(rule: &Rule) -> Self {
        let ext = ext(&rule.name);
        Self {
            name: rule.name.clone(),
            prefix: Vec::new(),
            utf_tail: Vec::new(),
            is_text: !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "pdf"),
            csv: rule.header.as_ref().map(|h| {
                Csv::new(
                    if ext == "tsv" { b'\t' } else { b',' },
                    h.clone(),
                    rule.min_rows,
                    rule.max_rows,
                    rule.date_check.clone(),
                )
            }),
        }
    }
    pub fn push(&mut self, b: &[u8]) -> R<()> {
        let rem = 262 - self.prefix.len();
        self.prefix.extend_from_slice(&b[..b.len().min(rem)]);
        if self.is_text {
            if b.iter().any(|b| *b < 32 && !matches!(*b, 9 | 10 | 13)) {
                return Err("selected file does not meet expected format: binary controls".into());
            }
            let mut tail = std::mem::take(&mut self.utf_tail);
            tail.extend_from_slice(b);
            match std::str::from_utf8(&tail) {
                Ok(_) => (),
                Err(e) if e.error_len().is_none() => {
                    self.utf_tail.extend_from_slice(&tail[e.valid_up_to()..])
                }
                Err(_) => {
                    return Err("selected file does not meet expected format: invalid UTF-8".into());
                }
            }
        }
        if let Some(c) = &mut self.csv {
            c.push(b)?
        }
        Ok(())
    }
    pub fn finish(mut self) -> R<Option<Value>> {
        if nested_magic(&self.prefix) {
            return Err("nested archive/container signature".into());
        }
        let magic = match ext(&self.name).as_str() {
            "pdf" => self.prefix.starts_with(b"%PDF-"),
            "png" => self.prefix.starts_with(b"\x89PNG\r\n\x1a\n"),
            "jpg" | "jpeg" => self.prefix.starts_with(b"\xff\xd8\xff"),
            _ => self.utf_tail.is_empty(),
        };
        if !magic {
            return Err("selected file does not meet expected format".into());
        }
        self.csv.take().map(Csv::finish).transpose()
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Start,
    Plain,
    Quoted,
    AfterQuote,
}
struct Csv {
    delimiter: u8,
    headers: Vec<String>,
    min: Option<u64>,
    max: Option<u64>,
    date_check: Option<(usize, String)>,
    state: State,
    field: Vec<u8>,
    fields: usize,
    rows: u64,
    first_done: bool,
    line_open: bool,
    after_cr: bool,
    formula_cells: u64,
    first_byte: bool,
    field_bytes: usize,
    record_bytes: usize,
    initial: Vec<u8>,
}
impl Csv {
    fn new(
        delimiter: u8,
        headers: Vec<String>,
        min: Option<u64>,
        max: Option<u64>,
        date_check: Option<(usize, String)>,
    ) -> Self {
        Self {
            delimiter,
            headers,
            min,
            max,
            date_check,
            state: State::Start,
            field: vec![],
            fields: 0,
            rows: 0,
            first_done: false,
            line_open: false,
            after_cr: false,
            formula_cells: 0,
            first_byte: true,
            field_bytes: 0,
            record_bytes: 0,
            initial: vec![],
        }
    }
    fn push(&mut self, b: &[u8]) -> R<()> {
        // Buffer the first <=3 bytes only, stripping an optional UTF-8 BOM.
        let mut used = 0;
        if self.initial.len() < 3 {
            let take = (3 - self.initial.len()).min(b.len());
            self.initial.extend_from_slice(&b[..take]);
            used = take;
            if self.initial.len() == 3 {
                let prefix = self.initial.clone();
                if prefix != b"\xef\xbb\xbf" {
                    for x in prefix {
                        self.byte(x)?
                    }
                }
            }
        }
        if self.initial.len() == 3 {
            for &x in &b[used..] {
                self.byte(x)?
            }
        }
        Ok(())
    }
    fn content(&mut self, b: u8) -> R<()> {
        self.field_bytes += 1;
        if self.field_bytes > 1024 * 1024 {
            return Err("CSV field exceeds 1 MiB limit".into());
        }
        if self.first_byte && b != b' ' && b != b'\t' && b != b'\n' && b != b'\r' {
            if matches!(b, b'=' | b'+' | b'-' | b'@') {
                self.formula_cells += 1;
            }
            self.first_byte = false
        }
        if !self.first_done
            || self
                .date_check
                .as_ref()
                .is_some_and(|(i, _)| *i == self.fields)
        {
            if self.field.len() >= 256 {
                return Err("CSV header exceeds field limit".into());
            }
            self.field.push(b)
        }
        Ok(())
    }
    fn field_end(&mut self) -> R<()> {
        if self.fields >= self.headers.len() {
            return Err("CSV column count mismatch".into());
        }
        if !self.first_done && self.field != self.headers[self.fields].as_bytes() {
            return Err("CSV header mismatch".into());
        }
        if self.first_done
            && let Some((i, d)) = &self.date_check
            && *i == self.fields
            && self.field != d.as_bytes()
        {
            return Err("CSV report date mismatch".into());
        }
        self.fields += 1;
        self.field.clear();
        self.first_byte = true;
        self.field_bytes = 0;
        self.state = State::Start;
        Ok(())
    }
    fn line_end(&mut self) -> R<()> {
        self.field_end()?;
        if self.fields != self.headers.len() {
            return Err("CSV column count mismatch".into());
        }
        if self.first_done {
            self.rows += 1;
            if self.max.is_some_and(|m| self.rows > m) {
                return Err("CSV maximum rows exceeded".into());
            }
        } else {
            self.first_done = true
        }
        self.fields = 0;
        self.line_open = false;
        self.record_bytes = 0;
        Ok(())
    }
    fn byte(&mut self, b: u8) -> R<()> {
        if self.after_cr {
            self.after_cr = false;
            if b == b'\n' {
                return Ok(());
            }
        }
        self.record_bytes += 1;
        if self.record_bytes > 4 * 1024 * 1024 {
            return Err("CSV record exceeds 4 MiB limit".into());
        }
        self.line_open = true;
        match self.state {
            State::Quoted => {
                if b == b'"' {
                    self.state = State::AfterQuote
                } else {
                    self.content(b)?
                }
            }
            State::AfterQuote => {
                if b == b'"' {
                    self.content(b)?;
                    self.state = State::Quoted
                } else if b == self.delimiter {
                    self.field_end()?
                } else if matches!(b, b'\r' | b'\n') {
                    self.line_end()?;
                    self.after_cr = b == b'\r'
                } else {
                    return Err("CSV data follows closing quote".into());
                }
            }
            State::Start | State::Plain => {
                if b == b'"' {
                    if self.state != State::Start {
                        return Err("CSV quote in unquoted field".into());
                    }
                    self.state = State::Quoted
                } else if b == self.delimiter {
                    self.field_end()?
                } else if matches!(b, b'\r' | b'\n') {
                    self.line_end()?;
                    self.after_cr = b == b'\r'
                } else {
                    self.content(b)?;
                    self.state = State::Plain
                }
            }
        }
        Ok(())
    }
    fn finish(mut self) -> R<Value> {
        if self.initial.len() < 3 {
            for b in self.initial.clone() {
                self.byte(b)?
            }
        }
        if self.state == State::Quoted {
            return Err("CSV unterminated quoted field".into());
        }
        if self.line_open {
            self.line_end()?
        }
        if !self.first_done {
            return Err("CSV is empty or missing header".into());
        }
        if self.date_check.is_some() && self.rows == 0 {
            return Err("CSV has no data rows to check date".into());
        }
        if self.min.is_some_and(|m| self.rows < m) {
            return Err("CSV minimum rows not met".into());
        }
        Ok(
            json!({"header_match":true,"date_checked":self.date_check.is_some(),"rows":self.rows,"formula_like_cells":self.formula_cells,"formula_hint_not_sanitised":self.formula_cells>0}),
        )
    }
}
