//! Bodies that an application read differently, found by tests/parsers/run.py.
//! Each has to raise an error or show the rules what the application sees.

use std::rc::Rc;
use tripfuse::seclang::{Mode, Parser};
use tripfuse::tx::Tx;

const RULES: &str = r#"SecRuleEngine DetectionOnly
SecRequestBodyAccess On
SecRule REQUEST_HEADERS:Content-Type "@rx ^application/json" "id:9,phase:1,pass,nolog,ctl:requestBodyProcessor=JSON"
SecRule REQBODY_ERROR|MULTIPART_STRICT_ERROR "!@eq 0" "id:1,phase:2,pass,log"
SecRule ARGS_NAMES "@contains secret" "id:2,phase:2,pass,log"
"#;

fn hits(kind: &str, body: &str) -> Vec<u32> {
    let mut p = Parser::default();
    p.text(RULES, ".".as_ref(), "t").unwrap();
    let mut t = Tx::new(Rc::new(p.finish().unwrap()), Some(Mode::Detect));
    t.request_line(b"POST", b"/", b"HTTP/1.1", b"POST / HTTP/1.1");
    t.request_header(b"Content-Type", kind.as_bytes());
    t.run(1);
    t.request_body(body.as_bytes(), false);
    t.run(2);
    t.hits.iter().map(|h| h.rule).collect()
}

const MULTIPART: &str = "multipart/form-data; boundary=b";
const PART: &str = "--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n";

/// python-multipart, @fastify/busboy: the value goes on.
#[test]
fn bare_lf_before_a_delimiter() {
    let next = "--b\r\nContent-Disposition: form-data; name=\"c\"\r\nX: hidden\r\n\r\n2\r\n--b--\r\n";
    assert_eq!(hits(MULTIPART, &format!("{PART}1\r\n{next}")), []);
    assert_eq!(hits(MULTIPART, &format!("{PART}1\n{next}")), [1]);
}

/// PHP: the delimiter is the value.
#[test]
fn delimiter_right_after_part_headers() {
    assert_eq!(hits(MULTIPART, &format!("{PART}\r\n--b--\r\n")), []);
    assert_eq!(hits(MULTIPART, &format!("{PART}--b--\r\n")), [1]);
}

/// The Python package multipart: a file becomes a field without a name.
#[test]
fn tab_in_a_content_disposition() {
    let body = |blank| format!("--b\r\nContent-Disposition: form-data; name=\"a\";{blank}filename=\"f\"\r\n\r\n1\r\n--b--\r\n");
    assert_eq!(hits(MULTIPART, &body(" ")), []);
    assert_eq!(hits(MULTIPART, &body("\t")), [1]);
}

/// @fastify/busboy looks only at the start of the media type.
#[test]
fn media_type_that_begins_like_multipart() {
    assert_eq!(hits("multipart/form-datax; boundary=b", &format!("{PART}1\r\n--b--\r\n")), [1]);
}

#[test]
fn names_without_a_value_in_json() {
    for body in [r#"{"secret":{}}"#, r#"{"secret":[]}"#, r#"[{"a":{"secret":{ }}}]"#, r#"{"secret":[[]]}"#] {
        assert_eq!(hits("application/json", body), [2], "{body}");
    }
    for body in ["{}", "[]", "[{}]"] {
        assert_eq!(hits("application/json", body), [], "{body}");
    }
}

/// Node turns U+2027 into a quote if there is a bad escape in the same text.
#[test]
fn unescaped_characters_next_to_a_bad_escape() {
    let form = "application/x-www-form-urlencoded";
    for body in ["a=\u{2027}%ff", "a=\u{2027}%", "a=1&b\u{2027}=%zz", "a=%ff=\u{2027}"] {
        assert_eq!(hits(form, body), [1], "{body}");
    }
    for body in ["a=\u{2027}", "a=%ff", "a=\u{2027}%41", "a=\u{e9}%c3%a9", "a=\u{2027}&b=%ff"] {
        assert_eq!(hits(form, body), [], "{body}");
    }
}

/// Django decodes HTML in file names and drops what cannot be printed.
#[test]
fn file_names_that_django_changes() {
    let body = |name| format!("--b\r\nContent-Disposition: form-data; name=\"a\"; filename=\"{name}\"\r\n\r\n1\r\n--b--\r\n");
    for name in ["a.ph&#112;", "a.ph&#x70;", "a.ph&#112", "a&period;php", "a&amp;b", "&ltimg", "a.p\x0bhp", "a.php\x1f", "a.p\thp"] {
        assert_eq!(hits(MULTIPART, &body(name)), [1], "{name}");
    }
    for name in ["R&D.pdf", "a & b; c.txt", "a&b", "&", "12.30\u{202f}PM.png", "a#1;.txt"] {
        assert_eq!(hits(MULTIPART, &body(name)), [], "{name}");
    }
}

/// PHP: the blank is a part of the boundary.
#[test]
fn blank_behind_the_boundary() {
    let body = format!("{PART}1\r\n--b--\r\n");
    for kind in ["multipart/form-data; boundary=b;a=b", "multipart/form-data; boundary=\"b\" ; a=b", "multipart/form-data; boundary=b "] {
        assert_eq!(hits(kind, &body), [], "{kind}");
    }
    for kind in ["multipart/form-data; boundary=b ;a=b", "multipart/form-data; boundary=b\t; a=b", "multipart/form-data; boundary=b\t"] {
        assert_eq!(hits(kind, &body), [1], "{kind}");
    }
}
