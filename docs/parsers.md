# Bodies as applications read them

A rule protects only against what it gets to see. If the engine reads a body differently from the application behind it, an attack can hide in the difference. So [tests/parsers](../tests/parsers) makes bodies, valid ones and slightly broken ones, and compares:

    tests/parsers/run.sh --count 100000 --seed 7

| Format | Compared with |
|---|---|
| Multipart | PHP, Werkzeug, Django, `python-multipart` (Starlette, FastAPI), `multipart` (Bottle), Busboy, `@fastify/busboy`, Commons FileUpload |
| Forms | PHP, Werkzeug, Django, `urllib.parse`, Busboy, `querystring`, `URLSearchParams` |
| JSON | PHP, Python, `JSON.parse`, Jackson |
| XML | PHP (libxml2), ElementTree (expat), the DOM parser of Java |

It fails if an application sees a name, value or file name that the engine neither shows to the rules nor reports as an error. The opposite is no fault. The output says how many bodies each application could read: from a third of those in JSON to nearly all forms. The engine uses [rules/recommended.conf](../rules/recommended.conf). The versions of the libraries are pinned in `tests/parsers`; Node, Java and Python are those of the machine, and so is PHP unless you add `--php tests/parsers/php-in-docker.sh`, as CI does: PHP 8.3 of Ubuntu 24.04 stops in the middle of some of these bodies.

## Found and fixed

| Body | What the application did |
|---|---|
| A bare LF before a multipart delimiter | `python-multipart` and `@fastify/busboy` read on, so part headers became part of the value |
| A multipart delimiter right after the part headers | PHP takes it for the value |
| `boundary=b ;` with a blank | PHP takes the blank for a part of the boundary |
| A tab in a Content-Disposition | `multipart` does not see the name and file name behind it, and a file becomes a field |
| `multipart/form-datax` | `@fastify/busboy` accepts it |
| HTML entities and control characters in file names | Django decodes or drops them, so `a.ph&#112;` becomes `a.php` |
| `{"name":{}}` and `{"name":[]}` | Rules did not see the name |
| Unescaped U+2027 next to a bad escape in a form | `querystring` and `URLSearchParams` in Node turn it into `'`, and other characters into any other sign |

## Differences that stay

The comparison lets these pass. In all of them the rules see the text, but not in the same form, so **do not rely on a rule for one argument or file name alone**.

| Difference | Who |
|---|---|
| Names and file names lose blanks at both ends | Django, Commons FileUpload |
| File names lose the folders in front | Django, PHP, Busboy, Commons FileUpload |
| `a.b` and `a b` become `a_b`, `a[b]` an array, text behind a zero byte or the last bracket is dropped | PHP |
| `%22` in names and file names becomes `"` | Werkzeug, `multipart` |
| File names: characters outside ASCII that cannot be printed are dropped, and `&copy` without a semicolon is decoded | Django |
| `multipart/mixed` is read like a form. For media types that the engine does not parse, rules see the raw body, and OWASP CRS refuses this one | Commons FileUpload |
| Characters outside ASCII, and what replaces invalid ones | All |
| Spaces and line ends in XML | All |
