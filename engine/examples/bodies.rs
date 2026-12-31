//! What the engine sees in request bodies, for tests/parsers/run.py. Reads
//! Content-Type and body, each behind its length (4 bytes, big endian), and
//! writes one line of JSON for each pair, in which a character is a byte.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::rc::Rc;
use tripfuse::body;
use tripfuse::seclang::{Mode, Parser};
use tripfuse::tx::Tx;

const RECOMMENDED: &str = include_str!("../../rules/recommended.conf");
/// Its rules for a body with an error.
const ERRORS: [u32; 2] = [200002, 200003];
const PROCESSOR: &str = r#"
SecRule REQBODY_PROCESSOR "@streq URLENCODED" "id:2,phase:2,pass,log"
SecRule REQBODY_PROCESSOR "@streq MULTIPART" "id:3,phase:2,pass,log"
SecRule REQBODY_PROCESSOR "@streq JSON" "id:4,phase:2,pass,log"
SecRule REQBODY_PROCESSOR "@streq XML" "id:5,phase:2,pass,log"
"#;
/// As in RECOMMENDED.
const DEPTH: usize = 64;
const MAX: usize = 1000;

fn text(out: &mut String, s: &[u8]) {
    out.push('"');
    for b in s {
        match b {
            b'"' | b'\\' => { out.push('\\'); out.push(*b as char) }
            b' '..=b'~' => out.push(*b as char),
            _ => { let _ = write!(out, "\\u{b:04x}"); }
        }
    }
    out.push('"');
}

fn pairs<'a>(out: &mut String, list: impl Iterator<Item = (&'a [u8], &'a [u8])>) {
    out.push('[');
    for (i, (a, b)) in list.enumerate() {
        out.push_str(if i > 0 { ",[" } else { "[" });
        text(out, a);
        out.push(',');
        text(out, b);
        out.push(']');
    }
    out.push(']');
}

fn field(input: &mut impl Read) -> Option<Vec<u8>> {
    let mut n = [0; 4];
    input.read_exact(&mut n).ok()?;
    let mut v = vec![0; u32::from_be_bytes(n) as usize];
    input.read_exact(&mut v).ok()?;
    Some(v)
}

fn main() {
    let mut p = Parser::default();
    p.text(RECOMMENDED, ".".as_ref(), "recommended.conf").unwrap();
    p.text(PROCESSOR, ".".as_ref(), "bodies").unwrap();
    let rules = Rc::new(p.finish().unwrap());
    let (mut input, mut output) = (io::stdin().lock(), io::BufWriter::new(io::stdout().lock()));
    while let (Some(kind), Some(data)) = (field(&mut input), field(&mut input)) {
        let mut t = Tx::new(rules.clone(), Some(Mode::Detect));
        t.request_line(b"POST", b"/", b"HTTP/1.1", b"POST / HTTP/1.1");
        t.request_header(b"Content-Type", &kind);
        t.run(1);
        t.request_body(&data, false);
        t.run(2);
        let ids: Vec<u32> = t.hits.iter().map(|h| h.rule).collect();
        let (mut fields, mut files) = (vec![], vec![]);
        // The transaction gets its variables from the same functions.
        match ids.iter().find(|i| **i < 10) {
            Some(2) => fields = body::urlencoded(&data, b'&').collect(),
            Some(3) => if let Ok(m) = body::multipart(&data, &kind, MAX) {
                fields = m.fields;
                files = m.files.into_iter().map(|f| (f.0, f.1)).collect();
            },
            Some(4) => fields = body::json(&data, DEPTH, MAX).unwrap_or_default(),
            Some(5) => if let Ok((text, attrs)) = body::xml(&data, DEPTH, MAX) {
                fields.push((b"text".to_vec(), text));
                fields.extend(attrs.into_iter().map(|a| (b"attr".to_vec(), a)));
            },
            _ => {}
        }
        let read = ids.iter().any(|i| *i < 10);
        let mut line = format!("{{\"error\":{},\"read\":{read},\"fields\":", ids.iter().any(|i| ERRORS.contains(i)));
        pairs(&mut line, fields.iter().map(|f| (&f.0[..], &f.1[..])));
        line.push_str(",\"files\":");
        pairs(&mut line, files.iter().map(|f| (&f.0[..], &f.1[..])));
        line.push_str("}\n");
        output.write_all(line.as_bytes()).unwrap();
        output.flush().unwrap();
    }
}
