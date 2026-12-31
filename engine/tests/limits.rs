//! What one request may cost.

use std::rc::Rc;
use tripfuse::seclang::Parser;
use tripfuse::tx::Tx;

/// nginx cannot send an error page with a status such as 200.
#[test]
fn a_default_status_has_to_be_a_refusal() {
    let load = |status: &str| {
        let rules = format!("SecDefaultAction \"phase:2,log,deny,status:{status}\"");
        Parser::default().text(&rules, ".".as_ref(), "t").is_ok()
    };
    assert!(load("403") && load("302"));
    assert!(!load("200") && !load("99") && !load("600"));
}

/// The rule comes from the operator, the number of matches from the client.
#[test]
fn a_variable_cannot_grow_without_end() {
    let run = |rules: &str, args: usize| {
        let mut p = Parser::default();
        p.text(&format!("SecRuleEngine On\n{rules}"), ".".as_ref(), "t").unwrap();
        let mut t = Tx::new(Rc::new(p.finish().unwrap()), None);
        let uri = format!("/?{}", "a=1&".repeat(args));
        t.request_line(b"GET", uri.as_bytes(), b"HTTP/1.1", b"");
        (t.run(1), t.out_of_time())
    };
    // No limit of time is set.
    let double = r#"SecRule ARGS "@rx 1" "id:1,phase:1,pass,nolog,setvar:tx.a=%{tx.a}%{tx.a}x""#;
    let name = r#"SecRule ARGS "@rx 1" "id:1,phase:1,pass,nolog,setvar:tx.a=%{tx.a}%{tx.a}x,setvar:tx.%{tx.a}b=1""#;
    for rules in [double, name] {
        assert_eq!(run(rules, 10), (false, false));
        assert_eq!(run(rules, 60), (true, true));
    }
    let small = r#"SecRule ARGS "@rx 1" "id:1,phase:1,pass,nolog,setvar:tx.a=%{tx.a}x""#;
    assert_eq!(run(small, 900), (false, false));
}
