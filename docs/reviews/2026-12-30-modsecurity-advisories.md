# The published ModSecurity advisories, tried on this engine

- Date: 2026-12-30
- Reviewer: Claude Opus 5.6
- Code: `v0.3.0-alpha.1`; the fixes are in the same change as this document
- **Still needed:** the fixes were written by the reviewer, so somebody else has to review them

ModSecurity and its nginx connector solve the same problems as this project. All 96 advisories that were public on 2026-12-30 for version 3 of the library (82) and for the connector (14) were compared with our engine and module, from their descriptions, not from the code of the fixes. Those for version 2 alone were left out.

**12 of them applied to `v0.3.0-alpha.1`, wholly or in part, and are fixed.** 65 do not apply, with a test for each. 14 are about features that do not exist here; a rule that asks for one does not load. 3 do not apply according to the code, without a test. 2 are known limits.

Tests that start with `ghsa_` are in `engine/tests/advisories.rs`, the others in `tests/nginx/test_module.py`. Every test for a fix was seen to fail without it. nginx 1.30.9.

## Fixed

| Advisory | What happened here | Test |
|---|---|---|
| [28fm-c3cp-5cjf](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-28fm-c3cp-5cjf) | Some parsers end an unquoted boundary at the first separator. A field for them was file content for the rules | `ghsa_28fm_c3cp_5cjf_*` |
| [mm72-hhwm-8428](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-mm72-hhwm-8428) | `filename= "x"` with a blank, and `filename=*`: a file for the rules, a field for Werkzeug or Python's `email` | `ghsa_mm72_*` |
| [rhcj-369w-cjx7](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-rhcj-369w-cjx7) | The name of a part was copied once per header line, up to 32 times. A body of 12 MB took 800 MB | `ghsa_rhcj_*` |
| [x7fw-2fmw-2rgh](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-x7fw-2fmw-2rgh) | XML 1.1 was read by the rules of 1.0. It is refused now | `ghsa_x7fw_*` |
| [47mw-9m43-92jv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-47mw-9m43-92jv) | `t:utf8toUnicode` left UTF-8 sequences that are longer than allowed as they were | `ghsa_47mw_*` |
| [xxww-r6jm-qh9p](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-xxww-r6jm-qh9p) | `t:htmlEntityDecode` did not decode `&ltimg` | `ghsa_xxww_*` |
| [cxqf-vgrr-xxrv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-cxqf-vgrr-xxrv) | `t:htmlEntityDecode` knew 11 names. Now it knows all that stand for one ASCII character | `ghsa_cxqf_*` |
| [jc9j-wm7g-6mf3](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-jc9j-wm7g-6mf3) | Forms were read, but a tab before the media type kept rules from choosing the parser for JSON and XML | `ghsa_jc9j_*` |
| [9mwg-4g8r-7jrf](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-9mwg-4g8r-7jrf) | The body of a refused request reached the service behind `error_page /uri` or `post_action` | `test_9mwg_*` |
| [9f3j-c4wv-h6jg](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-9f3j-c4wv-h6jg) | A client that did not take the error page at once got the refused response behind it | `test_9f3j_*` |
| [7hhv-x783-78j8](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-7hhv-x783-78j8) | The same after a refusal in phase 3, or for the size of the response | `test_7hhv_*` |
| [2h3m-xwfc-8qw3](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2h3m-xwfc-8qw3) | Rules of phase 4 did not run if the body of the response was not inspected | `test_2h3m_*` |

## Not affected

| Advisory | Why | Test |
|---|---|---|
| [m5gx-rm2g-vhx4](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-m5gx-rm2g-vhx4) | Encoded words in names raise an error | `ghsa_m5gx_*` |
| [qgf7-g997-9888](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-qgf7-g997-9888) | So does a backslash in a name | `ghsa_qgf7_*` |
| [7hxp-rxw5-4wmh](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-7hxp-rxw5-4wmh) | A bad Content-Disposition ends the parsing | `ghsa_rhcj_*` |
| [fh6q-524m-g494](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-fh6q-524m-g494) | A bare CR in a part header raises an error | `ghsa_fh6q_*` |
| [7q3j-r64m-8gqp](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-7q3j-r64m-8gqp) | Delimiter lines of any length are compared | `ghsa_7q3j_*` |
| [2292-qq94-gv8r](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2292-qq94-gv8r) | The whole body is searched for the boundary | `ghsa_2292_*` |
| [9mcv-6mfg-5rh7](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-9mcv-6mfg-5rh7), [qgrh-jpmm-4gjv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-qgrh-jpmm-4gjv), [3f8r-632r-7f7r](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-3f8r-632r-7f7r), [6vc5-6jv2-23c5](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-6vc5-6jv2-23c5), [2c7f-4p3h-5444](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2c7f-4p3h-5444), [5pww-8rfg-9crf](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-5pww-8rfg-9crf) | `filename*` raises an error, except next to the same name in ASCII | `ghsa_on_extended_file_names` |
| [5xf6-vj93-f8mr](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-5xf6-vj93-f8mr) | A second `filename` is an error, also after an empty one | `ghsa_5xf6_*` |
| [44gg-v9jw-j7ch](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-44gg-v9jw-j7ch) | Fields of a multipart body count like all others | `ghsa_44gg_*` |
| [vpmv-338m-22vx](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vpmv-338m-22vx) | An empty boundary is an error | `ghsa_vpmv_*` |
| [f2wv-xwh6-49f2](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-f2wv-xwh6-49f2) | So is `multipart/mixed` inside | `ghsa_f2wv_*` |
| [rcw9-2f5r-7p88](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-rcw9-2f5r-7p88) | Line breaks stay | `ghsa_rcw9_*` |
| [9cv2-877h-9hmm](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-9cv2-877h-9hmm) | Anything after the JSON document is an error | `ghsa_9cv2_*` |
| [96jg-6hw7-88gr](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-96jg-6hw7-88gr) | The length of all names together has a limit | `ghsa_96jg_*` |
| [g946-5f24-9jg5](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-g946-5f24-9jg5), [4mh4-w2xj-wwww](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-4mh4-w2xj-wwww), [2x73-pmqm-jpgv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2x73-pmqm-jpgv), [686g-x7hq-qvqf](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-686g-x7hq-qvqf), [hjm5-7qww-m57w](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-hjm5-7qww-m57w) | A document type declaration is an error, so there are no entities and no defaults | `ghsa_on_document_types_in_xml` |
| [9rc3-6x6f-c8qw](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-9rc3-6x6f-c8qw), [82g5-vc3j-xfr5](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-82g5-vc3j-xfr5) | XML in an encoding that the rules cannot read is an error | `ghsa_9rc3_*` |
| [4678-fgqf-c58f](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-4678-fgqf-c58f) | Rules see attributes and mixed content. `SecParseXmlIntoArgs` does not exist here | `ghsa_4678_*` |
| [w9w4-g8f2-6x2w](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-w9w4-g8f2-6x2w) | The parsers are always built in | `ghsa_w9w4_*` |
| [rc8j-45h6-f49q](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-rc8j-45h6-f49q) | The odd digit comes first | `ghsa_rc8j_*` |
| [6g2j-2436-v8x8](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-6g2j-2436-v8x8) | Bytes outside the alphabet are skipped | `ghsa_6g2j_*` |
| [4j47-8qcr-jf59](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-4j47-8qcr-jf59), [wwwj-74pc-mqg6](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-wwwj-74pc-mqg6) | Padding in the wrong place loses nothing | `ghsa_4j47_*` |
| [r2fc-q8vq-3p5r](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-r2fc-q8vq-3p5r) | All newlines of CSS are known | `ghsa_r2fc_*` |
| [qjgm-7gp4-f8qq](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-qjgm-7gp4-f8qq) | No buffer whose size depends on the processor | `ghsa_47mw_*` |
| [v36c-6mp3-f3p9](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-v36c-6mp3-f3p9), [qrch-pjfr-9g47](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-qrch-pjfr-9g47) | A comment ends with its line, and the next one is seen | `ghsa_v36c_*` |
| [42w7-rmv5-4x2j](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-42w7-rmv5-4x2j) | Leading zeros are read | `ghsa_42w7_*` |
| [367x-ppw2-2mrv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-367x-ppw2-2mrv) | Only `..` itself leads to the parent | `ghsa_367x_*` |
| [rgrg-m6jp-jjcg](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-rgrg-m6jp-jjcg) | A change is found by comparing | `ghsa_rgrg_*` |
| [g6w5-g5v7-94m5](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-g6w5-g5v7-94m5) | A cookie without a name is kept | `ghsa_g6w5_*` |
| [p9mv-4x95-hm55](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-p9mv-4x95-hm55) | Scheme and host are taken off first | `ghsa_p9mv_*` |
| [3whg-22vv-595h](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-3whg-22vv-595h) | `SERVER_NAME` is in lower case, without a dot at the end | `ghsa_3whg_*` |
| [xf4x-wc54-3v5x](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-xf4x-wc54-3v5x) | The whole value has to be an address | `ghsa_xf4x_*` |
| [h297-22wh-624q](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-h297-22wh-624q) | A skip ends with its phase, and a missing marker is a load error | `ghsa_h297_*` |
| [2939-fr28-hww6](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2939-fr28-hww6) | Blanks after `!` are skipped | `ghsa_2939_*` |
| [rhq8-q449-6r57](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-rhq8-q449-6r57) | The last setting counts, also across files | `ghsa_rhq8_*` |
| [2qcj-gv95-j6mv](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-2qcj-gv95-j6mv) | The separator is read whatever follows it | `ghsa_2qcj_*` |
| [3qj7-7m5f-hp4v](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-3qj7-7m5f-hp4v) | Selectors are read as written, or are a load error | `ghsa_3qj7_*` |
| [q794-hcfq-9599](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-q794-hcfq-9599) | An exclusion stays in its collection | `ghsa_q794_*` |
| [j87m-vm3f-93p4](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-j87m-vm3f-93p4) | Phrases come from the `aho-corasick` library | `ghsa_j87m_*` |
| [qf32-9h56-9jp3](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-qf32-9h56-9jp3) | 16,000 cookies and 50 rules: under a second in a debug build | `ghsa_qf32_*` |
| [p77v-w499-wwqp](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-p77v-w499-wwqp) | Only the last match is kept | `ghsa_p77v_*` |
| [wmv5-gp2j-p998](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-wmv5-gp2j-p998) | One message per rule | `ghsa_wmv5_*` |
| [44j9-r678-m47c](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-44j9-r678-m47c), [vmg8-j66p-vgvw](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vmg8-j66p-vgvw) | Blanks and case in the media type of a response do not matter | `ghsa_44j9_*` |
| [9346-fcqm-h4vp](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-9346-fcqm-h4vp) | Quotes in the log are escaped | `test_log_lines_cannot_be_forged` |
| [chwp-3pfw-qxhq](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-chwp-3pfw-qxhq) | A response is held up to its limit, and only if it is inspected | `test_response_over_the_limit_passes_whole` |
| [92w2-mw7w-rqh4](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-92w2-mw7w-rqh4) | Ranges are cut after the inspection. See the known limits for a `Range` that reaches the application | `test_92w2_*` |
| [278m-3w2f-cc2q](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-278m-3w2f-cc2q) | `error_page` as a way to route is inspected | `test_278m_*` |
| [3456-jqw9-4gr4](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-3456-jqw9-4gr4) | A redirect starts again with the rules of the target | `Redirects` |
| [jqxg-36p5-9cm3](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-jqxg-36p5-9cm3) | What was not inspected is not sent | `test_jqxg_*` |
| [qhmw-95pf-vvf2](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-qhmw-95pf-vvf2) | An empty method is an empty text | `test_qhmw_*` |
| [r356-2ww2-r69w](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-r356-2ww2-r69w) | A missing body is checked for | `test_r356_*` |
| [h468-rphv-32xj](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-h468-rphv-32xj) | The page for a refused body is sent | `test_h468_*` |
| [7748-q8qp-wp28](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-7748-q8qp-wp28) | No connection stays behind | `test_no_connection_is_left_behind` |

## About something that does not exist here

A rule or directive that needs it is a load error: `ghsa_on_what_is_not_there`, `ghsa_7fm7_*`.

| Advisory | Feature |
|---|---|
| [6xv7-6fhc-jqxq](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-6xv7-6fhc-jqxq), [8xhq-p394-q6fp](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-8xhq-p394-q6fp) | Lua |
| [vf75-9r8x-6pq3](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vf75-9r8x-6pq3), [vgfq-qpqm-wp66](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vgfq-qpqm-wp66) | `FILES_TMPNAMES`, `FILES_TMP_CONTENT` |
| [vfrh-2w66-6rp2](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vfrh-2w66-6rp2), [925v-h679-9fj7](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-925v-h679-9fj7) | `@inspectFile` |
| [g2cc-j69w-g935](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-g2cc-j69w-g935), [vwr3-7x7g-7p9w](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-vwr3-7x7g-7p9w) | `@verifyCC`, `@verifyCPF`, `@verifySSN`, `@verifySVNR` |
| [67wx-88wj-22fj](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-67wx-88wj-22fj), [5m93-4h75-3p2w](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-5m93-4h75-3p2w) | `@rxGlobal` |
| [77pg-9cpm-6q99](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-77pg-9cpm-6q99) | `@geoLookup` |
| [7fm7-grqq-f9x2](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-7fm7-grqq-f9x2) | `FULL_REQUEST` |
| [36c5-qm92-2fc5](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-36c5-qm92-2fc5) | Persistent collections |
| [jx3r-phvx-2jmj](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-jx3r-phvx-2jmj) | `SecParseXmlIntoArgs` |

## Not affected, without a test

| Advisory | Why |
|---|---|
| [x7j5-xv47-cxxw](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-x7j5-xv47-cxxw) | A body in a file is read through the descriptor that nginx holds, and a failure refuses the request |
| [gp35-rwgg-2p8w](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-gp35-rwgg-2p8w) | No audit log |
| [j26w-g42c-6wqm](https://github.com/owasp-modsecurity/ModSecurity/security/advisories/GHSA-j26w-g42c-6wqm) | One thread per worker, and no such record |

## Known limits

| Advisory | State |
|---|---|
| [mqhv-6cqv-jxp6](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-mqhv-6cqv-jxp6) | A compressed response of the application is not read, but counted. `proxy_set_header Accept-Encoding "";` prevents it |
| [4p43-6vgc-x9j9](https://github.com/owasp-modsecurity/ModSecurity-nginx/security/advisories/GHSA-4p43-6vgc-x9j9) | Files behind `auth_request` are inspected (`test_4p43_*`). What SSI includes is not, like all subrequests |
