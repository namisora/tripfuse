//! What was published about ModSecurity 3, tried on this engine. One test for
//! each advisory, named after it. The list with the reasons is in
//! docs/reviews/2026-12-30-modsecurity-advisories.md.

use std::rc::Rc;
use std::time::{Duration, Instant};
use tripfuse::seclang::{Mode, Parser};
use tripfuse::tx::Tx;

/// As in the recommended configuration: 200000 to 200004.
const RECOMMENDED: &str = r#"SecRuleEngine DetectionOnly
SecRequestBodyAccess On
SecResponseBodyAccess On
SecResponseBodyMimeType text/plain text/html
SecArgumentsLimit 1000
SecRequestBodyNoFilesLimit 131072
SecRule REQUEST_HEADERS:Content-Type "@rx (?i)^(?:application(?:/soap\+|/)|text/)xml" "id:91,phase:1,pass,nolog,ctl:requestBodyProcessor=XML"
SecRule REQUEST_HEADERS:Content-Type "@rx (?i)^application/json" "id:92,phase:1,pass,nolog,ctl:requestBodyProcessor=JSON"
SecRule REQBODY_ERROR "!@eq 0" "id:1,phase:2,pass,log"
SecRule MULTIPART_STRICT_ERROR "!@eq 0" "id:2,phase:2,pass,log"
"#;
const FORM: &str = "application/x-www-form-urlencoded";
const MULTI: &str = "multipart/form-data; boundary=b";

fn loads(rules: &str) -> Result<(), String> {
    let mut p = Parser::default();
    p.text(&format!("{RECOMMENDED}{rules}"), ".".as_ref(), "t")?;
    p.finish().map(|_| ())
}

struct Request<'a> {
    uri: &'a str,
    headers: Vec<(&'a str, &'a str)>,
    body: &'a [u8],
}

fn begin(rules: &str, r: &Request) -> Tx {
    let mut p = Parser::default();
    p.text(&format!("{RECOMMENDED}{rules}"), ".".as_ref(), "t").unwrap();
    let mut t = Tx::new(Rc::new(p.finish().unwrap()), Some(Mode::Detect));
    t.connection(b"192.0.2.1", 1024, 80, b"x");
    t.request_line(b"POST", r.uri.as_bytes(), b"HTTP/1.1", format!("POST {} HTTP/1.1", r.uri).as_bytes());
    for (k, v) in &r.headers {
        t.request_header(k.as_bytes(), v.as_bytes());
    }
    t.run(1);
    t.request_body(r.body, false);
    t.run(2);
    t
}

/// The rules that matched, without what the recommended configuration sets up.
fn hits(rules: &str, r: &Request) -> Vec<u32> {
    begin(rules, r).hits.iter().map(|h| h.rule).collect()
}
fn post(rules: &str, content_type: &str, body: &[u8]) -> Vec<u32> {
    hits(rules, &Request { uri: "/", headers: vec![("Content-Type", content_type)], body })
}
fn get(rules: &str, uri: &str) -> Vec<u32> {
    hits(rules, &Request { uri, headers: vec![], body: b"" })
}
fn header(rules: &str, name: &str, value: &str) -> Vec<u32> {
    hits(rules, &Request { uri: "/", headers: vec![(name, value)], body: b"" })
}

/// A part with this Content-Disposition, or other header lines, raises an error.
fn part_is_doubted(headers: &str) {
    let body = format!("--b\r\n{headers}\r\n\r\npayload\r\n--b--\r\n");
    assert!(!post("", MULTI, body.as_bytes()).is_empty(), "nothing said about {headers:?}");
}
fn body_is_refused(content_type: &str, body: &[u8]) {
    assert!(post("", content_type, body).contains(&1), "accepted: {}", String::from_utf8_lossy(&body[..body.len().min(200)]));
}

/// `value`, percent-encoded, matches after these transformations.
fn seen_through(transforms: &str, value: &[u8], wanted: &str) {
    let pattern: String = wanted.bytes().map(|b| format!("\\x{b:02x}")).collect();
    let rule = format!("SecRule ARGS:x \"@rx {pattern}\" \"id:10,phase:2,pass,log,t:none,{transforms}\"");
    let encoded: String = value.iter().map(|b| format!("%{b:02x}")).collect();
    assert_eq!(get(&rule, &format!("/?x={encoded}")), [10], "{transforms} hides {wanted:?} in {:?}", String::from_utf8_lossy(value));
}

fn quickly(what: &str, f: impl FnOnce()) {
    let start = Instant::now();
    f();
    // Quadratic work takes minutes here in a debug build, linear work well under a second.
    assert!(start.elapsed() < Duration::from_secs(10), "{what} took {:?}", start.elapsed());
}

/// Resident memory at its highest, in MB.
fn peak() -> usize {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|l| l.trim().split(' ').next()?.parse::<usize>().ok()).unwrap_or(0) / 1024
}

// ------------------------------------------------------- multipart

#[test]
fn ghsa_m5gx_rm2g_vhx4_encoded_words() {
    part_is_doubted("Content-Disposition: form-data; name=\"=?UTF-8?B?aWQ=?=\"");
    part_is_doubted("Content-Disposition: form-data; name=\"=?UTF-8?Q?id?=\"");
    part_is_doubted("Content-Disposition: form-data; name=\"a\"; filename=\"=?UTF-8?Q?a.php?=\"");
}

#[test]
fn ghsa_qgf7_g997_9888_backslashes_in_names() {
    part_is_doubted(r#"Content-Disposition: form-data; name="i\d""#);
    part_is_doubted(r#"Content-Disposition: form-data; name="user[name]\\"; filename="a.txt""#);
}

#[test]
fn ghsa_rhcj_369w_cjx7_and_7hxp_rxw5_4wmh_long_part_names() {
    let name = "n".repeat(12_000_000);
    let lines = "a:b\r\n".repeat(31);
    let body = format!("--b\r\nContent-Disposition: form-data; name=\"{name}\"\r\n{lines}\r\nx\r\n--b--\r\n");
    let before = peak();
    assert!(post("", MULTI, body.as_bytes()).contains(&1));
    let more = peak().saturating_sub(before);
    assert!(more < 100, "a body of 12 MB took {more} MB");
}

#[test]
fn ghsa_fh6q_524m_g494_bare_cr_in_a_part_header() {
    part_is_doubted("Content-Disposition: form-data; name=\"a\"\rX: y; filename=\"a\"");
    part_is_doubted("X: y\rContent-Disposition: form-data; name=\"a\"");
}

#[test]
fn ghsa_28fm_c3cp_5cjf_boundary_with_separators() {
    for b in ["a,b", "a b", "'a'", "a/b", "a(b", "a:b", "a=b", "a?b"] {
        let body = format!("--{b}\r\nContent-Disposition: form-data; name=\"f\"; filename=\"f\"\r\n\r\n\
            --a\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\npayload\r\n--a--\r\n--{b}--\r\n");
        assert!(!post("", &format!("multipart/form-data; boundary={b}"), body.as_bytes()).is_empty(), "boundary {b}");
    }
}

#[test]
fn ghsa_28fm_c3cp_5cjf_quotes_elsewhere_do_not_count() {
    let body = "--a/b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"f\"\r\n\r\n\
        --a\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\npayload\r\n--a--\r\n--a/b--\r\n";
    assert!(!post("", "multipart/form-data; c=\"a/b\"; boundary=a/b", body.as_bytes()).is_empty());
    // In quotes everybody reads all of it, and `=` alone is what some Java clients send.
    assert_eq!(post("", "multipart/form-data; boundary=\"a/b\"", body.as_bytes()), []);
    let body = "------=_Part_1\r\nContent-Disposition: form-data; name=\"x\"\r\n\r\n1\r\n------=_Part_1--\r\n";
    assert_eq!(post("", "multipart/form-data; boundary=----=_Part_1", body.as_bytes()), []);
}

#[test]
fn ghsa_7q3j_r64m_8gqp_short_delimiter_lines() {
    let file = "Content-Disposition: form-data; name=\"f\"; filename=\"f\"\r\n\r\n";
    let field = "Content-Disposition: form-data; name=\"x\"\r\n\r\npayload\r\n";
    let body = format!("--a\r\n{file}--a\0\r\n{field}--a--\r\n");
    assert!(!post("", "multipart/form-data; boundary=a", body.as_bytes()).is_empty());
    body_is_refused("multipart/form-data; boundary=", format!("--\n{field}----\n").as_bytes());
}

#[test]
fn ghsa_2292_qq94_gv8r_boundary_far_into_a_line() {
    for fill in [10, 4090, 4096, 5000, 70_000] {
        let body = format!("--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"f\"\r\n\r\n{}--b\r\n\
            Content-Disposition: form-data; name=\"x\"\r\n\r\npayload\r\n--b--\r\n", "z".repeat(fill));
        assert!(!post("", MULTI, body.as_bytes()).is_empty(), "after {fill} bytes");
    }
}

#[test]
fn ghsa_on_extended_file_names() {
    let start = "Content-Disposition: form-data; name=\"a\"";
    // 9mcv-6mfg-5rh7, qgrh-jpmm-4gjv, 3f8r-632r-7f7r (twice), 6vc5-6jv2-23c5, 2c7f-4p3h-5444, 5pww-8rfg-9crf
    part_is_doubted(&format!("{start}; filename*=UTF-8'\"'a; filename=\"shell.php\"; x="));
    part_is_doubted(&format!("{start}; filename=\"x\"; filename*=UTF-8''"));
    part_is_doubted(&format!("{start}; filename=\"a.txt\"; filename*=IBM037''%A2%88%85%93%93%4B%91%A2%97"));
    part_is_doubted(&format!("{start}; filename=\"a.txt\"; filename*=utf-16''%FF%FE"));
    part_is_doubted(&format!("{start}; filename*=UTF-8''a.txt"));
    part_is_doubted(&format!("{start}; filename=\"blocked.php\"; filename*=utf-8''safe.jpg"));
    part_is_doubted(&format!("{start}; filename=\"safe.jpg\"; filename*=utf-8''shell.php"));
}

#[test]
fn ghsa_5xf6_vj93_f8mr_second_file_name_after_an_empty_one() {
    part_is_doubted("Content-Disposition: form-data; name=\"a\"; filename=\"\"; filename=\"a.pdf\"");
}

#[test]
fn ghsa_mm72_hhwm_8428_unusual_file_names() {
    for f in ["={x}", "=*", "=}", "=a.php*.txt", "= \"x\"", "=\t\"x\"", " =\"x\"", "= x"] {
        part_is_doubted(&format!("Content-Disposition: form-data; name=\"a\"; filename{f}"));
    }
}

#[test]
fn ghsa_44gg_v9jw_j7ch_many_multipart_fields() {
    let body = "--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nx\r\n".repeat(1100) + "--b--\r\n";
    body_is_refused(MULTI, body.as_bytes());
    let body = "--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n12345\r\n".repeat(3) + "--b--\r\n";
    assert_eq!(post("SecRule ARGS_COMBINED_SIZE \"@eq 18\" \"id:10,phase:2,pass,log\"", MULTI, body.as_bytes()), [10]);
}

#[test]
fn ghsa_vpmv_338m_22vx_empty_boundary() {
    let body = b"--\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nx\r\n----\r\n";
    body_is_refused("multipart/form-data; boundary=\"\"", body);
    body_is_refused("multipart/form-data; boundary=", body);
}

#[test]
fn ghsa_f2wv_xwh6_49f2_nested_multipart() {
    part_is_doubted("Content-Disposition: form-data; name=\"a\"\r\nContent-Type: multipart/mixed; boundary=c");
}

#[test]
fn ghsa_rcw9_2f5r_7p88_line_breaks_stay() {
    let rule = "SecRule ARGS:a \"@rx ^A\\r\\nB\\nC$\" \"id:10,phase:2,pass,log\"";
    assert_eq!(post(rule, MULTI, b"--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\nA\r\nB\nC\r\n--b--\r\n"), [10]);
}

// ------------------------------------------------------- JSON and XML

#[test]
fn ghsa_9cv2_877h_9hmm_text_after_json() {
    for body in [&b"{}\"&q=<script>"[..], b"{}x", b"{}\"a\"", b"1\"", b"[]\""] {
        body_is_refused("application/json", body);
    }
}

#[test]
fn ghsa_96jg_6hw7_88gr_names_of_everything_around() {
    let body = format!("{{\"{}\":[{}1]}}", "k".repeat(100_000), "1,".repeat(900));
    let before = peak();
    body_is_refused("application/json", body.as_bytes());
    let more = peak().saturating_sub(before);
    assert!(more < 50, "{more} MB");
}

#[test]
fn ghsa_on_document_types_in_xml() {
    // g946-5f24-9jg5, hjm5-7qww-m57w, 4mh4-w2xj-wwww, 2x73-pmqm-jpgv, 686g-x7hq-qvqf
    for body in [
        "<!DOCTYPE a [<!ATTLIST a b CDATA \"payload\">]><a/>",
        "<!DOCTYPE a SYSTEM \"x\" [<!ENTITY e \"payload\">]><a>&e;</a>",
        "<!DOCTYPE a [<!ENTITY e \"payload\">]><a>&e;</a>",
        "<!DOCTYPE a [<!ENTITY a \"\">]><a/>",
        "<a>&e;</a>",
    ] {
        body_is_refused("text/xml", body.as_bytes());
    }
}

#[test]
fn ghsa_9rc3_6x6f_c8qw_and_82g5_vc3j_xfr5_encodings_of_xml() {
    let utf16: Vec<u8> = [0xfeffu16].into_iter().chain("<a>payload</a>".encode_utf16()).chain([0xd800]).flat_map(u16::to_le_bytes).collect();
    body_is_refused("text/xml", &utf16);
    for e in ["KOI-7", "LATIN-GREEK", "ISO646-DE", "IBM037", "UTF-7", "UTF-16"] {
        body_is_refused("text/xml", format!("<?xml version=\"1.0\" encoding=\"{e}\"?><a>x</a>").as_bytes());
    }
}

#[test]
fn ghsa_4678_fgqf_c58f_attributes_and_mixed_content() {
    assert!(loads("SecParseXmlIntoArgs OnlyArgs").is_err());
    let rule = "SecRule XML:/*|XML://@* \"@contains payload\" \"id:10,phase:2,pass,log\"";
    assert_eq!(post(rule, "text/xml", b"<a b=\"payload\"/>"), [10]);
    assert_eq!(post(rule, "text/xml", b"<a>payload<b/></a>"), [10]);
}

#[test]
fn ghsa_x7fw_2fmw_2rgh_xml_1_1() {
    body_is_refused("text/xml", "<?xml version=\"1.1\"?><a>1\u{85}union\u{2028}select</a>".as_bytes());
    body_is_refused("text/xml", b"<?xml version = '1.1' encoding='UTF-8'?><a/>");
    assert_eq!(post("", "text/xml", b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><a/>"), []);
    assert_eq!(post("", "text/xml", b"<?xml version='1.0'?><a/>"), []);
}

#[test]
fn ghsa_w9w4_g8f2_6x2w_parsers_are_always_there() {
    let rule = "SecRule ARGS|XML:/* \"@contains payload\" \"id:10,phase:2,pass,log\"";
    assert_eq!(post(rule, "text/xml", b"<a>payload</a>"), [10]);
    assert_eq!(post(rule, "application/json", b"{\"a\":\"payload\"}"), [10]);
}

// ------------------------------------------------------- transformations

#[test]
fn ghsa_rc8j_45h6_f49q_odd_hex_literals() {
    seen_through("t:sqlHexDecode", b"0x96576616c", "eval");
    seen_through("t:sqlHexDecode", b"0x9", "\t");
}

#[test]
fn ghsa_6g2j_2436_v8x8_malformed_base64() {
    for t in ["t:base64Decode", "t:base64DecodeExt"] {
        for v in [&b"cGF5bG9hZA"[..], b"cGF5.bG9hZA==", b"cGF5\0bG9hZA==", b"cG F5bG9hZA==", b"cGF5bG9hZAA"] {
            seen_through(t, v, "payload");
        }
    }
}

#[test]
fn ghsa_4j47_8qcr_jf59_and_wwwj_74pc_mqg6_stray_padding() {
    // Whoever stops at the padding reads the first part, whoever goes on reads more.
    for t in ["t:base64Decode", "t:base64DecodeExt"] {
        seen_through(t, b"cGF5bG9hZA==A==", "payload");
        seen_through(t, b"cGF5bG9hZHh4A==", "payload");
        seen_through(t, b"dzBzV==YWxlcnQoMSk=", "w0s");
    }
}

#[test]
fn ghsa_r2fc_q8vq_3p5r_newlines_in_css() {
    for v in [&b"@\\69\r\nmport"[..], b"@i\\\r\nmport", b"@i\\\rmport", b"@i\\\x0cmport", b"@i\\\nmport", b"@\\69\rmport"] {
        seen_through("t:cssDecode", v, "@import");
    }
}

#[test]
fn ghsa_47mw_9m43_92jv_and_qjgm_7gp4_f8qq_utf8_to_unicode() {
    seen_through("t:utf8toUnicode", "\u{ff1c}".as_bytes(), "%uff1c");
    // `<script` with every character longer than allowed, in two and in three bytes.
    let two: Vec<u8> = b"<script".iter().flat_map(|b| [0xc0 | b >> 6, 0x80 | b & 0x3f]).collect();
    let three: Vec<u8> = b"<script".iter().flat_map(|b| [0xe0, 0x80 | b >> 6, 0x80 | b & 0x3f]).collect();
    seen_through("t:utf8toUnicode,t:urlDecodeUni", &two, "<script");
    seen_through("t:utf8toUnicode,t:urlDecodeUni", &three, "<script");
}

#[test]
fn ghsa_v36c_6mp3_f3p9_and_qrch_pjfr_9g47_comments() {
    seen_through("t:removeComments", b"a--\npayload", "payload");
    seen_through("t:removeComments", b"a#\npayload", "payload");
    seen_through("t:removeComments", b"/**/un/*A*//*B*/ion/**/", "union");
}

#[test]
fn ghsa_xxww_r6jm_qh9p_references_without_a_semicolon() {
    seen_through("t:htmlEntityDecode", b"&ltimg src=&quotx&quotonerror=1&gt1", "<img src=\"x\"onerror=1>1");
    seen_through("t:htmlEntityDecode", b"a&ampb&LTscript", "a&b<script");
    // Only with the semicolon.
    seen_through("t:htmlEntityDecode", b"&colonx", "&colonx");
}

#[test]
fn ghsa_cxqf_vgrr_xxrv_all_references_to_ascii() {
    // From https://html.spec.whatwg.org/entities.json: every name for one ASCII character.
    for (names, c) in [
        ("Tab", "\t"), ("NewLine", "\n"), ("excl", "!"), ("quot QUOT", "\""), ("num", "#"), ("dollar", "$"), ("percnt", "%"),
        ("amp AMP", "&"), ("apos", "'"), ("lpar", "("), ("rpar", ")"), ("ast midast", "*"), ("plus", "+"), ("comma", ","),
        ("period", "."), ("sol", "/"), ("colon", ":"), ("semi", ";"), ("lt LT", "<"), ("equals", "="), ("gt GT", ">"), ("quest", "?"),
        ("commat", "@"), ("lsqb lbrack", "["), ("bsol", "\\"), ("rsqb rbrack", "]"), ("Hat", "^"), ("lowbar UnderBar", "_"),
        ("grave DiacriticalGrave", "`"), ("lcub lbrace", "{"), ("verbar vert VerticalLine", "|"), ("rcub rbrace", "}"),
    ] {
        for n in names.split(' ') {
            seen_through("t:htmlEntityDecode", format!("x&{n};y").as_bytes(), &format!("x{c}y"));
        }
    }
}

#[test]
fn ghsa_42w7_rmv5_4x2j_leading_zeros() {
    seen_through("t:htmlEntityDecode", b"&#00000000000060;a&#x000000000003c;b", "<a<b");
}

#[test]
fn ghsa_367x_ppw2_2mrv_segments_that_end_in_dots() {
    seen_through("t:normalizePath", b"/etc/passwd..", "/etc/passwd..");
    seen_through("t:normalizePath", b"Thanks..", "Thanks..");
    seen_through("t:normalizePathWin", b"C:\\windows\\win.ini..", "/windows/win.ini..");
    seen_through("t:normalizePathWin", b"c:\\\\\\windows\\\\\\system32", "/windows/system32");
    seen_through("t:normalizePath", b"/a/..", "/");
}

#[test]
fn ghsa_rgrg_m6jp_jjcg_multimatch_sees_every_change() {
    for (t, value, want) in [
        ("compressWhitespace", "union%09select", "union select"), ("compressWhitespace", "union%0bselect", "union select"),
        ("cmdLine", "WHOAMI", "whoami"), ("cssDecode", "u%5cnion", "union"),
    ] {
        let rule = format!("SecRule ARGS:x \"@contains {want}\" \"id:10,phase:2,pass,log,t:none,t:{t},multiMatch\"");
        assert_eq!(get(&rule, &format!("/?x={value}")), [10], "{t}");
    }
}

// ------------------------------------------------------- requests

#[test]
fn ghsa_jc9j_wm7g_6mf3_tab_before_the_media_type() {
    let rule = "SecRule ARGS:a|XML:/* \"@streq payload\" \"id:10,phase:2,pass,log\"";
    for (t, body) in [
        (FORM, &b"a=payload"[..]), (MULTI, b"--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\npayload\r\n--b--\r\n"), ("text/xml", b"<a>payload</a>"),
    ] {
        assert_eq!(post(rule, &format!("\t{t}"), body), [10], "{t}");
        // At the end, PHP takes the tab for a part of the boundary.
        let expected: &[u32] = if t == MULTI { &[1, 2] } else { &[10] };
        assert_eq!(post(rule, &format!(" \t{t}\t"), body), expected, "{t}");
    }
    let json = "SecRule ARGS:json.a \"@streq payload\" \"id:10,phase:2,pass,log\"";
    assert_eq!(post(json, "\tapplication/json", b"{\"a\":\"payload\"}"), [10]);
}

#[test]
fn ghsa_g6w5_g5v7_94m5_cookies_without_a_name() {
    let rule = "SecRule REQUEST_COOKIES \"@contains payload\" \"id:10,phase:1,pass,log\"";
    assert_eq!(header(rule, "Cookie", "a=1; =payload"), [10]);
    assert_eq!(header(rule, "Cookie", "=payload"), [10]);
}

#[test]
fn ghsa_p9mv_4x95_hm55_absolute_form() {
    let rules = "SecRule REQUEST_FILENAME \"@streq /admin/users\" \"id:10,phase:1,pass,log\"\nSecRule REQUEST_URI \"@beginsWith /admin/\" \"id:11,phase:1,pass,log\"\n\
        SecRule PATH_INFO \"@streq /admin/users\" \"id:12,phase:1,pass,log\"\nSecRule REQUEST_BASENAME \"@streq users\" \"id:13,phase:1,pass,log\"";
    assert_eq!(get(rules, "http://host/admin/users?x=//y/z"), [10, 11, 12, 13]);
    assert_eq!(get("SecRule REQUEST_BASENAME \"@streq host\" \"id:10,phase:1,pass,log\"", "http://host?x=/y"), []);
}

#[test]
fn ghsa_3whg_22vv_595h_server_name() {
    for (host, name) in [("ADMIN.Example.COM", "admin.example.com"), ("admin.example.com.", "admin.example.com"), ("admin.example.com.:81", "admin.example.com"),
        ("[2001:DB8::1]:8443", "[2001:db8::1]")] {
        assert_eq!(header(&format!("SecRule SERVER_NAME \"@streq {name}\" \"id:10,phase:1,pass,log\""), "Host", host), [10], "{host}");
    }
}

#[test]
fn ghsa_7fm7_grqq_f9x2_full_request() {
    assert!(loads("SecRule FULL_REQUEST \"@contains x\" \"id:10,phase:2,pass\"").is_err());
    assert!(loads("SecRule FULL_REQUEST_LENGTH \"@gt 1\" \"id:10,phase:2,pass\"").is_err());
}

#[test]
fn ghsa_xf4x_wc54_3v5x_address_before_a_nul() {
    let rule = "SecRule ARGS:host \"!@ipMatch 10.0.0.0/24\" \"id:10,phase:1,pass,log\"";
    assert_eq!(get(rule, "/?host=10.0.0.5%00@169.254.169.254"), [10]);
    assert_eq!(get(rule, "/?host=10.0.0.5"), []);
}

// ------------------------------------------------------- rules as written

#[test]
fn ghsa_h297_22wh_624q_skip_ends_with_its_phase() {
    let later = "SecRule ARGS:x \"@streq 1\" \"id:10,phase:2,pass,log\"";
    // In phase 1 the marker comes before the rule, or not at all.
    let rules = format!("SecMarker END\nSecRule ARGS:x \"@streq 1\" \"id:9,phase:1,pass,nolog,skipAfter:END\"\n{later}");
    assert!(loads(&rules).is_err() || get(&rules, "/?x=1") == [10]);
    let rules = format!("SecRule ARGS:x \"@streq 1\" \"id:9,phase:1,pass,nolog,skip:5\"\n{later}");
    assert!(loads(&rules).is_err() || get(&rules, "/?x=1") == [10]);
}

#[test]
fn ghsa_2939_fr28_hww6_blank_after_the_exclamation_mark() {
    for op in ["!@beginsWith /admin", "! @beginsWith /admin", "!  @beginsWith /admin", "!\t@beginsWith /admin"] {
        let rule = format!("SecRule REQUEST_URI \"{op}\" \"id:10,phase:1,pass,log\"");
        assert_eq!((get(&rule, "/admin/x"), get(&rule, "/x")), (vec![], vec![10]), "{op}");
    }
}

#[test]
fn ghsa_rhq8_q449_6r57_later_settings_win() {
    let mut p = Parser::default();
    p.text("SecRuleEngine DetectionOnly\nSecDefaultAction \"phase:2,log,deny,status:403\"", ".".as_ref(), "a").unwrap();
    p.text("SecRuleEngine On\nSecRule ARGS:x \"@streq 1\" \"id:10,phase:2,block\"", ".".as_ref(), "b").unwrap();
    let mut t = Tx::new(Rc::new(p.finish().unwrap()), None);
    t.request_line(b"GET", b"/?x=1", b"HTTP/1.1", b"");
    t.run(1);
    t.request_body(b"", false);
    assert!(t.run(2));
}

#[test]
fn ghsa_2qcj_gv95_j6mv_separator_followed_by_something() {
    for line in ["SecArgumentSeparator ;", "SecArgumentSeparator ; ", "SecArgumentSeparator ;\t", "SecArgumentSeparator ;\r", "SecArgumentSeparator \";\"\r"] {
        let rules = format!("{line}\nSecRule ARGS:b \"@streq payload\" \"id:10,phase:1,pass,log\"");
        assert!(loads(&rules).is_err() || get(&rules, "/?a=1;b=payload") == [10], "{line:?}");
    }
    let rules = "SecArgumentSeparator ,\nSecRule ARGS:b \"@streq payload\" \"id:10,phase:1,pass,log\"";
    assert_eq!(get(rules, "/?a=1,b=payload"), [10]);
}

#[test]
fn ghsa_3qj7_7m5f_hp4v_selectors() {
    for sel in ["ARGS:'/^x$/'|REQUEST_HEADERS:a|ARGS:'/^y$/'", "ARGS:/^x$/", "ARGS:'x'", "ARGS:/x=?/"] {
        let rule = format!("SecRule {sel} \"@streq payload\" \"id:10,phase:1,pass,log\"");
        assert!(loads(&rule).is_err() || get(&rule, "/?x=payload") == [10], "{sel}");
    }
    let rule = "SecRule ARGS:'/^x$/'|REQUEST_HEADERS:a|ARGS:'/^y$/' \"@streq payload\" \"id:10,phase:1,pass,log\"";
    assert!(loads(rule).is_err() || header(rule, "a", "payload") == [10]);
    // Positive look-around is a load error, not a literal key.
    assert!(loads("SecRule ARGS:/(?=x)/ \"@streq payload\" \"id:10,phase:1,pass\"").is_err());
}

#[test]
fn ghsa_q794_hcfq_9599_exclusions_stay_in_their_collection() {
    let rule = "SecRule ARGS|REQUEST_COOKIES \"@streq payload\" \"id:10,phase:1,pass,log,tag:'t'\"\n";
    for update in ["SecRuleUpdateTargetById 10 \"!REQUEST_COOKIES:/.*/\"", "SecRuleUpdateTargetByTag t \"!REQUEST_COOKIES:/.*/\""] {
        assert_eq!(get(&format!("{rule}{update}"), "/?a=payload"), [10], "{update}");
        assert_eq!(header(&format!("{rule}{update}"), "Cookie", "a=payload"), [], "{update}");
    }
}

#[test]
fn ghsa_j87m_vm3f_93p4_every_phrase_is_found() {
    let rule = "SecRule ARGS:x \"@pm abcd bcx cy he she hers \u{e9}t\u{e9}\" \"id:10,phase:1,pass,log\"";
    for v in ["abcx", "abcy", "ushers", "xhe", "aabcd", "%c3%a9t%c3%a9"] {
        assert_eq!(get(rule, &format!("/?x={v}")), [10], "{v}");
    }
}

#[test]
fn ghsa_on_what_is_not_there() {
    // A rule that needs something this engine does not have is a load error.
    for (ids, rules) in [
        ("6xv7-6fhc-jqxq 8xhq-p394-q6fp", "SecRuleScript a.lua \"id:10\""),
        ("vf75-9r8x-6pq3", "SecRule FILES_TMPNAMES:a \"@rx x\" \"id:10,phase:2,pass\""),
        ("vfrh-2w66-6rp2 925v-h679-9fj7", "SecRule ARGS \"@inspectFile a.sh\" \"id:10,phase:2,pass\""),
        ("g2cc-j69w-g935", "SecRule ARGS \"@verifyCC \\d{13,}\" \"id:10,phase:2,pass\""),
        ("g2cc-j69w-g935 vwr3-7x7g-7p9w", "SecRule ARGS \"@verifyCPF x\" \"id:10,phase:2,pass\""),
        ("g2cc-j69w-g935 vwr3-7x7g-7p9w", "SecRule ARGS \"@verifySSN x\" \"id:10,phase:2,pass\""),
        ("g2cc-j69w-g935 vwr3-7x7g-7p9w", "SecRule ARGS \"@verifySVNR x\" \"id:10,phase:2,pass\""),
        ("67wx-88wj-22fj 5m93-4h75-3p2w", "SecRule ARGS \"@rxGlobal x\" \"id:10,phase:2,pass\""),
        ("77pg-9cpm-6q99", "SecRule REMOTE_ADDR \"@geoLookup\" \"id:10,phase:1,pass\""),
        ("vgfq-qpqm-wp66", "SecRule FILES_TMP_CONTENT \"@rx x\" \"id:10,phase:2,pass\""),
        ("36c5-qm92-2fc5", "SecRule SESSION:/x/ \"@rx x\" \"id:10,phase:1,pass\""),
        ("jx3r-phvx-2jmj 686g-x7hq-qvqf hjm5-7qww-m57w", "SecParseXmlIntoArgs On"),
    ] {
        assert!(loads(rules).is_err(), "{ids}: {rules}");
    }
}

// ------------------------------------------------------- time

#[test]
fn ghsa_qf32_9h56_9jp3_many_cookies() {
    let rules: String = (10..60).map(|n| format!("SecRule REQUEST_COOKIES|!REQUEST_COOKIES:/z/ \"@rx payload{n}\" \"id:{n},phase:1,pass,log\"\n")).collect();
    let cookies = "a;".repeat(16_000);
    quickly("16,000 cookies", || assert_eq!(header(&rules, "Cookie", &cookies), []));
}

#[test]
fn ghsa_p77v_w499_wwqp_reading_what_matched() {
    let rule = "SecRule ARGS \"@rx x\" \"id:10,phase:2,pass,nolog,setvar:'tx.a=%{MATCHED_VAR}',setvar:'tx.b=%{MATCHED_VAR_NAME}'\"";
    let body = "a=x&".repeat(1000);
    quickly("1,000 matches", || assert_eq!(post(rule, FORM, body.as_bytes()), []));
}

#[test]
fn ghsa_wmv5_gp2j_p998_messages_of_one_rule() {
    let rule = "SecRule REQUEST_COOKIES \"@rx a\" \"id:10,phase:1,pass,log,t:none,t:lowercase,multiMatch\"";
    let hits = header(rule, "Cookie", &"xA=Aa;".repeat(5000));
    assert!(hits.len() < 10, "{} messages", hits.len());
}

// ------------------------------------------------------- responses

fn response(rules: &str, content_type: &str) -> (Vec<u32>, bool) {
    let mut t = begin(rules, &Request { uri: "/", headers: vec![], body: b"" });
    t.response_status(200, b"HTTP/1.1");
    if !content_type.is_empty() {
        t.response_header(b"Content-Type", content_type.as_bytes());
    }
    t.run(3);
    let wanted = t.wants_response_body();
    if wanted {
        t.response_body(b"payload", false);
    }
    t.run(4);
    (t.hits.iter().map(|h| h.rule).collect(), wanted)
}

#[test]
fn ghsa_44j9_r678_m47c_and_vmg8_j66p_vgvw_media_type_of_a_response() {
    let rule = "SecRule RESPONSE_BODY \"@contains payload\" \"id:10,phase:4,pass,log\"";
    for t in ["text/html", "text/html ; charset=utf-8", "Text/Html", "text/html\t;charset=utf-8", " text/html"] {
        assert_eq!(response(rule, t), (vec![10], true), "{t}");
    }
}

#[test]
fn ghsa_2h3m_xwfc_8qw3_phase_4_without_a_body() {
    // The module runs phase 4 only with a body, see the test of the same name there.
    let rule = "SecRule RESPONSE_STATUS \"@streq 200\" \"id:10,phase:4,pass,log\"";
    assert_eq!(response(rule, "application/json"), (vec![10], false));
}
