#!/usr/bin/env python3
"""Compares how the engine and real applications read the same request bodies.

Makes bodies, valid ones and slightly broken ones, and gives each to the engine
and to parsers in Python, PHP, Node and Java. A difference counts only in one
direction: an application sees a name, a value or a file name that the engine
neither shows to the rules nor reports as an error.

Run it with run.sh, which gets what is needed. The bodies depend only on --seed.
"""
import argparse, collections, html, json, logging, multiprocessing, os, random, re, shutil, socket, struct, subprocess, sys, tempfile, threading, time, traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent
FORMATS = ("multipart", "json", "form", "xml")
BATCH = 500


# ------------------------------------------------------------------ bodies

class Maker:
    """Bodies of one format. Every value is another text, so that it can be recognized."""

    def __init__(self, fmt, rng):
        self.fmt, self.r, self.n = fmt, rng, 0

    def some(self, usual, odd, chance=0.12):
        """Mostly what everybody sends, sometimes something else."""
        return self.r.choice(odd) if self.r.random() < chance * self.rate else self.r.choice(usual)

    def word(self):
        self.n += 1
        return b"v%d" % (self.n % 1000)

    def make(self):
        # Most bodies must be fine for the engine, or there is nothing to compare.
        self.rate = self.r.choice((0.03, 0.1, 0.3, 1))
        kind, body = getattr(self, self.fmt)()
        if self.r.random() < 0.3:
            for _ in range(self.r.choice((1, 1, 1, 2, 3))):
                body = self.damage(body)
        return kind.strip(b" "), body  # as nginx does

    ODD = [b"\0", b"\t", b"\n", b"\r", b"\r\n", b" ", b'"', b"'", b"\\", b";", b"=", b"&", b"%", b"+", b"-", b"--", b"*", b",", b":", b"/",
           b"<", b">", b"[", b"]", b"{", b"}", b"#", b"\x0b", b"\x0c", b"\x1f", b"\x7f", b"\x80", b"\xa0", b"\xc0\xaf", b"\xc3\xa9", b"\xed\xa0\x80",
           b"\xe2\x80\xa8", b"\xef\xbb\xbf", b"\xff", b"\xff\xfe"]

    def damage(self, s):
        if not s:
            return self.r.choice(self.ODD)
        i = self.r.randrange(len(s) + 1)
        # Where something is separated from something else is where parsers disagree.
        marks = [m.start() for m in re.finditer(rb'[\r\n";:=&<>{}\[\],]|--', s)]
        if marks and self.r.random() < 0.7:
            i = self.r.choice(marks) + self.r.randrange(2)
        j = min(len(s), i + self.r.choice((1, 1, 1, 2, 3, 8, 30)))
        what = self.r.randrange(5)
        if what < 2:
            return s[:i] + self.r.choice(self.ODD) + s[i:]
        if what == 2:
            return s[:i] + s[j:]
        if what == 3:
            return s[:i] + self.r.choice(self.ODD) + s[j:]
        return s[:j] + s[i:j] + s[j:]

    def multipart(self):
        b = self.some([b"b", b"XyZ", b"----WebKitFormBoundary7MA4", b"-----------------------------1234"], [b"a:b", b"a=b", b"a b", b"a,b", b"a/b", b"b'c", b"(b)", b"b?", b"--", b"b-", b""])
        q = self.some([b"%s", b"%s", b'"%s"'], [b"'%s'", b' %s', b'"%s', b'%s"', b"%s ", b"%s\t", b"\t%s", b'"%s" ', b"\\%s", b'"\\%s"'], 0.06)
        key = self.some([b"boundary="], [b"Boundary=", b"BOUNDARY=", b"boundary =", b"boundary*=", b"boundary*0=", b"boundary=x; boundary=", b"xboundary=1; boundary=", b"boundary"], 0.06)
        kind = self.some([b"multipart/form-data"], [b"Multipart/Form-Data", b"multipart/form-data ", b" multipart/form-data", b"multipart/mixed", b"multipart/form-data,", b"\tmultipart/form-data", b"multipart/form-datax", b"multipart/ form-data"], 0.06)
        ctype = kind + self.some([b"; ", b";"], [b" ;", b", ", b" ", b";;", b"; ;", b"; charset=utf-8; ", b"; charset=utf-7; ", b'; a="; ', b'; a="x;y"; ', b"; a=b; "], 0.08) + key + q % b
        ctype += self.some([b""], [b";", b"; charset=utf-8", b"; charset=utf-16", b"; boundary=c", b"; a", b" ;a=b", b", x", b'; a="'], 0.08)
        nl = self.some([b"\r\n"], [b"\n", b"\r"], 0.05)
        out = [self.some([b""], [b"pre", nl, b"pre" + nl, b"--", b" "], 0.05)]
        for i in range(self.r.choice((1, 1, 2, 2, 3, 5))):
            if i:
                out.append(self.some([nl], [b"", b"\n", b"\r", nl + nl], 0.04))
            out += [b"--", b, self.some([b""], [b" ", b"\t", b"--", b"x", b"-", b";"], 0.04), self.some([nl], [b"\n", b"\r", b""], 0.04), self.part(nl, b)]
        out += [self.some([nl], [b"", b"\n"], 0.04), b"--", b, self.some([b"--"], [b"", b"-", b"-- ", b"--x"], 0.05), self.some([nl], [b"", b"tail", nl + b"tail", nl + b"--" + b + nl], 0.1)]
        return ctype, b"".join(out)

    def part(self, nl, b):
        name = self.value([b"n%d" % self.r.randrange(5)])
        disposition = self.some([b"form-data"], [b"Form-Data", b"form-data ", b"file", b"attachment", b"form-data,", b"", b"form-data;"], 0.05)
        params = [self.some([b"name"], [b"Name", b"name ", b" name", b"name*", b"name*0", b"nam", b"xname", b"name\\"], 0.05) + self.equals() + name]
        if self.r.random() < 0.35:
            params.append(self.some([b"filename"], [b"Filename", b"filename ", b"filename*", b"filename*0", b"filename*0*", b"filename*1", b"xfilename", b"file name"], 0.12) + self.equals() + self.value([b"f.txt", b"a.php", b""], True))
        while self.r.random() < 0.15 * self.rate:
            params.append(self.r.choice((params[-1], b"name=" + self.word(), b"filename=" + self.word(), b"filename*=utf-8''" + self.word(), b"filename*=" + self.word(), b"x", b'x="', b"x=y", b'x=";"', b"")))
        if self.r.random() < 0.15 * self.rate:
            self.r.shuffle(params)
        sep = self.some([b"; ", b";"], [b" ; ", b";;", b",", b" ", b";\t", b";" + nl + b" ", b"\\;"], 0.04)
        lines = [self.some([b"Content-Disposition: ", b"content-disposition:"], [b"Content-Disposition : ", b"Content-Disposition:\t", b"Content-Disposition", b" Content-Disposition: ", b"Content_Disposition: ", b"Content-Disposition:" + nl + b" ", b"Content-Disposition\0: "], 0.05) + sep.join([disposition] + params)]
        while self.r.random() < 0.3:
            lines.append(self.some((b"Content-Type: text/plain", b"Content-Type: text/plain; charset=utf-8", b"Content-Type: application/octet-stream", b"X: y"), (b"Content-Type: text/plain; charset=utf-7", b"Content-Type: multipart/mixed; boundary=c",
                b"Content-Transfer-Encoding: base64", b"Content-Transfer-Encoding: quoted-printable", b"Content-Transfer-Encoding: 8bit", b"X: y", b"X", b": y", b" folded", b"Content-Length: 1", b'Content-Disposition: form-data; name="other"'), 0.6))
        if self.r.random() < 0.15 * self.rate:
            self.r.shuffle(lines)
        data = self.word()
        if self.r.random() < 0.5 * self.rate:
            data = self.r.choice((b"", data + nl, nl + data, data + b"\r", data + b"\n", b"--" + data, b"--" + b + data, nl + b"--" + b + data, data + nl + b"--" + b + b"x" + nl, data + b"--" + b, data + b"\n--" + b + b"\n",
                data + b"\r--" + b + b"\r", b"dmFsdWU=", b"=41" + data, data + nl + b"--", data + b" " * 20, data * 3000))
        return nl.join(lines) + self.some([nl + nl], [nl, nl + b" " + nl, b"\n\n", b"\n\r\n", b"\r\n\n", b"\r\r", nl * 3], 0.04) + data

    def equals(self):
        return self.some([b"="], [b" =", b"= ", b" = ", b"=\t", b"==", b"", b"\t="], 0.04)

    def value(self, usual, path=False):
        v = self.r.choice(usual)
        if self.r.random() < 0.4 * self.rate:
            v = self.r.choice((v + b"%41", b"a.b", b"a[b]", b"a[b][c]", b"a[", b"a]b", b" a", b"a ", b"a b", b"=?utf-8?B?YQ==?=", b"a;b", b"a\\b", b'a\\"b', b"a\\\\", b"a\0b", b"a%22b", b"a%00", b"a&amp;b", b"&#97;", b"\xc3\xa9", b"\xff", b"a'b", b"", b"_x", b"__proto__")
                              + ((b"../a", b"c:\\d\\e.txt", b"d/e.txt", b"e.txt/", b"\\", b"..", b"a\\../b", b"a.ph&#112;", b"a&period;php", b"a&ltb", b"a.p\x0bhp", b"R&D.txt", b"a&copy.txt", b"a.p\xe2\x80\xafhp") if path else ()))
        return self.some([b'"%s"'], [b"%s", b"'%s'", b'"%s', b'%s"', b'"%s"x', b'"%s" ', b'"a" "%s"', b"utf-8''%s"], 0.12) % v

    def json(self):
        ctype = self.some([b"application/json"], [b"application/json; charset=utf-8", b"application/json;charset=utf-16", b"Application/JSON", b"application/vnd.api+json", b"application/json ", b"application/json; charset=utf-7"])
        body = self.json_value(0)
        if self.r.random() < 0.05:
            body = self.r.choice((b"\xef\xbb\xbf" + body, body + b"\0", body + b" x", body + body, b"\n" + body, body + b"//c", b"/**/" + body))
        elif self.r.random() < 0.02:
            body = body.decode("latin-1").encode(self.r.choice(("utf-16", "utf-16-le", "utf-16-be", "utf-32", "utf-32-le", "utf-32-be")))
        return ctype, body

    def json_text(self):
        v = self.word()
        if self.r.random() < 0.4 * self.rate:
            v = self.r.choice((v + rb"\n", rb"\u0041" + v, rb"\u00e9", rb"\ud83d\ude00", rb"\ud800", rb"\udc00\ud800", rb"\/" + v, rb"\\" + v, rb"\"" + v, rb"\u0000" + v, rb"\x41" + v, rb"\a" + v, rb"\u00" + v, b"\t" + v, b"\0" + v,
                b"\xff" + v, b"\xc3\xa9" + v, b"\xed\xa0\x80" + v, b"\xc0\xaf" + v, b"", b"__proto__", b"a.b", rb"\U0041", rb"\u+041", rb"\u 041"))
        return self.some([b'"%s"'], [b"'%s'", b"%s", b'"%s'], 0.02) % v

    def json_value(self, depth):
        kind = self.r.random() if depth < 4 else 1
        space = lambda: self.some([b"", b"", b" "], [b"\n", b"\t", b"\r", b"\x0b", b"\x0c", b"\xa0", b"/*c*/", b"\0"], 0.03)
        if kind < 0.45 or not depth:
            items = [space() + self.json_text() + space() + self.some([b":"], [b"=", b"::", b""], 0.01) + space() + self.json_value(depth + 1) for _ in range(self.r.randrange(4))]
            if items and self.r.random() < 0.1:
                items.append(self.r.choice(items).split(b":")[0] + b":" + self.json_value(depth + 1))
            return b"{" + self.some([b","], [b";", b",,", b""], 0.02).join(items) + self.some([b""], [b",", space()], 0.03) + b"}"
        if kind < 0.6:
            return b"[" + self.some([b","], [b", ", b",,"], 0.05).join(space() + self.json_value(depth + 1) for _ in range(self.r.randrange(4))) + self.some([b""], [b","], 0.03) + b"]"
        if kind < 0.75:
            return self.some([b"1", b"-2.5", b"true", b"false", b"null", b"1e3"], [b"01", b"1.", b".5", b"+1", b"0x10", b"NaN", b"Infinity", b"-Infinity", b"1E400", b"True", b"NULL", b"nul", b"-", b"1_0", b"12345678901234567890123"], 0.15)
        return self.json_text()

    def form(self):
        ctype = self.some([b"application/x-www-form-urlencoded"], [b"application/x-www-form-urlencoded; charset=utf-8", b"Application/X-WWW-Form-Urlencoded", b"application/x-www-form-urlencoded; charset=utf-7", b"application/x-www-form-urlencoded; charset=utf-16",
            b"application/x-www-form-urlencoded ", b"application/x-www-form-urlencoded;", b"\tapplication/x-www-form-urlencoded", b"application/x-www-form-urlencoded, text/plain", b"application/x-www-form-urlencoded text"])
        out = []
        for _ in range(self.r.choice((1, 2, 3, 6))):
            name, v = self.r.choice((b"a", b"b", b"c%d" % self.r.randrange(4))), self.word()
            if self.r.random() < 0.25:
                name = self.r.choice((b"a.b", b"a[b]", b"a[]", b"a[b][c]", b"a[", b"a]", b"%61", b"a%00b", b"+a", b"a+", b"a%20b", b"", b"%5fx", b"a%5Bb%5D", b"__proto__", b"a%", b"a%6", b"%C3%A9", b"[a", b"a%3Db"))
            if self.r.random() < 0.3:
                v = self.r.choice((v + b"%", v + b"%4", b"%41" + v, b"%u0041" + v, b"+" + v, b"%2B" + v, b"%26" + v, b"%00" + v, b"%zz" + v, b"%C0%AF" + v, b"%ED%A0%80", b"%FF" + v, b"%e9" + v, b"=" + v, v + b"=" + v, b"", b"%25" + v, b"%0d%0a" + v, v + b"#x", v + b"?x=y"))
            out.append(name + self.some([b"="], [b"", b"==", b"%3D"], 0.05) + v)
        return ctype, self.some([b"&"], [b";", b"&&", b"&amp;", b"\n", b"%26"], 0.06).join(out)

    def xml_text(self):
        v = self.word()
        if self.r.random() < 0.4 * self.rate:
            v = self.r.choice((b"&lt;" + v, b"&#65;" + v, b"&#x41;" + v, b"&#0;", b"&amp;lt;" + v, b"&quot;" + v, b"&nbsp;" + v, b"&" + v, b"&lt" + v, b"&#x110000;", b"&#13;" + v, b"\r\n" + v, v + b"\r" + v, b"\t" + v, b"\xc3\xa9" + v, b"\xff" + v, b"&#X41;" + v,
                b"&#065;" + v, b"&#xD800;", b"&LT;" + v, b"&apos;" + v, b"&e;", b"]]>" + v, b""))
        return v

    def xml(self):
        ctype = self.some([b"application/xml", b"text/xml"], [b"application/soap+xml", b"text/xml; charset=utf-8", b"text/xml; charset=utf-16", b"Text/XML"])
        head = self.some([b"", b'<?xml version="1.0"?>', b'<?xml version="1.0" encoding="utf-8"?>'], [b"<?xml version='1.0' encoding='utf-7'?>", b'<?xml version="1.0" encoding="utf-16"?>', b'<?xml version="1.0" encoding="iso-8859-1"?>', b'<?xml version="1.1"?>', b'<?xml version="1.0" standalone="yes"?>', b" <?xml version='1.0'?>",
            b"<!DOCTYPE a>", b'<!DOCTYPE a [<!ENTITY e "entity">]>', b"\xef\xbb\xbf", b"<!-- c -->", b"<?p i?>", b"\n", b'<?xml version="1.0" encoding="cp037"?>', b'<?xml version = "1.0" encoding = "windows-1252" ?>', b"<?xml?>", b"<?xml-stylesheet href='x'?>"], 0.2)
        body = head + self.element(0) + self.some([b""], [b"\n", b"<!-- c -->", b"x", b"<b/>", b"<?p?>", b"\0"], 0.05)
        if self.r.random() < 0.02:
            body = body.decode("latin-1").encode(self.r.choice(("utf-16", "utf-16-le", "utf-16-be", "utf-32")))
        return ctype, body

    def element(self, depth):
        name = self.some([b"a", b"b", b"c"], [b"x:a", b"a.b", b"a-b", b"\xc3\xa9", b"1a", b"A"], 0.05)
        attrs = b"".join(self.some([b" "], [b"\n", b"", b"\t", b"/"], 0.03) + (b"k%d" % i) + self.some([b"="], [b" = ", b""], 0.03) + self.some([b'"%s"', b"'%s'"], [b"%s", b'"%s\''], 0.02) % self.xml_text() for i in range(self.r.choice((0, 0, 1, 2))))
        if self.r.random() < 0.1:
            return b"<" + name + attrs + self.some([b"/>", b" />"], [b"/ >"], 0.02)
        inside = [self.element(depth + 1) if depth < 4 and self.r.random() < 0.35 else
                  self.some([self.xml_text()], [b"<!-- %s -->" % self.word(), b"<![CDATA[%s]]>" % self.word(), b"<![CDATA[<x>]]>" + self.word(), b"<?p %s?>" % self.word(), b"<![CDATA[", b"<!-- -- -->", b"<!-->", b"<![cdata[x]]>", b"<!--->" + self.word() + b"-->"], 0.25)
                  for _ in range(self.r.choice((1, 1, 2, 3)))]
        return b"<" + name + attrs + self.some([b">"], [b" >", b"\n>"], 0.05) + b"".join(inside) + b"</" + name + self.some([b">"], [b" >", b"\n>", b"/>", b" x>"], 0.04)


# ------------------------------------------------------------ applications

class Ended(Exception):
    """A parser is gone. The message has no part of a body."""


class Pipe:
    """A parser in another process, see engine/examples/bodies.rs."""

    def __init__(self, command):
        self.p = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    def see(self, batch):
        data = b"".join(struct.pack(">I", len(k)) + k + struct.pack(">I", len(b)) + b for k, b in batch)

        def write():
            try:
                self.p.stdin.write(data)
                self.p.stdin.flush()
            except BrokenPipeError:
                pass  # `see` finds out
        t = threading.Thread(target=write)
        t.start()
        lines = [self.p.stdout.readline() for _ in batch]
        t.join()
        if not lines[-1]:
            raise Ended(f"{self.p.args[0]} ended at body {lines.index(b'')} of the batch, code {self.p.wait()}")
        return [json.loads(l) for l in lines]


class Php:
    """PHP itself reads the body before a script starts, so it has to be asked over FastCGI."""

    def __init__(self, fmt, php, tmp):
        self.fmt, self.path = fmt, f"{tmp}/php-{os.getpid()}"
        options = {"max_input_vars": 1000, "display_errors": 0, "display_startup_errors": 0, "log_errors": 0, "post_max_size": "20M", "upload_tmp_dir": tmp, "enable_post_data_reading": 1, "opcache.enable": 1}
        self.crashes = 0
        self.command = [php, "-b", self.path] + [a for k, v in options.items() for a in ("-d", f"{k}={v}")]
        self.start()

    def start(self):
        if os.path.exists(self.path):
            os.unlink(self.path)
        self.p = subprocess.Popen(self.command, env=os.environ | {"PHP_FCGI_MAX_REQUESTS": "100000000"}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            if os.path.exists(self.path):
                break
            time.sleep(0.05)

    def see(self, batch):
        return [self.one(k, b) for k, b in batch]

    def one(self, kind, body):
        env = {b"SCRIPT_FILENAME": str(HERE / "app.php").encode(), b"REQUEST_METHOD": b"POST", b"QUERY_STRING": self.fmt.encode(), b"CONTENT_TYPE": kind, b"CONTENT_LENGTH": b"%d" % len(body), b"GATEWAY_INTERFACE": b"CGI/1.1", b"SERVER_PROTOCOL": b"HTTP/1.1", b"REDIRECT_STATUS": b"200"}
        params = b"".join(struct.pack(">II", len(k) | 1 << 31, len(v) | 1 << 31) + k + v for k, v in env.items())
        rec = lambda t, d: struct.pack(">BBHHBB", 1, t, 1, len(d), 0, 0) + d
        req = [rec(1, struct.pack(">HB5x", 1, 0)), rec(4, params), rec(4, b"")] + [rec(5, body[i:i + 65535]) for i in range(0, len(body), 65535)] + [rec(5, b"")]
        with socket.socket(socket.AF_UNIX) as s:
            s.connect(self.path)
            got = b""
            try:
                s.sendall(b"".join(req))
            except (BrokenPipeError, ConnectionResetError):
                pass
            try:
                while chunk := s.recv(1 << 16):
                    got += chunk
            except ConnectionResetError:
                pass  # PHP 8.3 does not read the rest of some broken bodies.
        out, i, ended = b"", 0, False
        while i + 8 <= len(got):
            _, t, _, n, pad, _ = struct.unpack(">BBHHBB", got[i:i + 8])
            if t == 6:
                out += got[i + 8:i + 8 + n]
            ended |= t == 3
            i += 8 + n + pad
        if not ended:
            try:
                code = self.p.wait(10)
            except subprocess.TimeoutExpired:
                raise Ended(f"php-cgi gave no whole answer, only {len(got)} bytes") from None
            self.crashes += 1
            if code >= 0 or self.crashes > 1000:
                raise Ended(f"php-cgi ended with code {code}")
            self.start()  # A crash. No application saw this body.
            return {"php": None}
        seen = json.loads(out.partition(b"\r\n\r\n")[2])
        return {"php": seen}


class Python:
    def __init__(self, fmt):
        self.fmt = fmt
        if fmt in ("multipart", "form"):
            import django
            from django.conf import settings
            settings.configure(DEFAULT_CHARSET="utf-8", DATA_UPLOAD_MAX_NUMBER_FIELDS=None, DATA_UPLOAD_MAX_MEMORY_SIZE=None, FILE_UPLOAD_HANDLERS=["django.core.files.uploadhandler.MemoryFileUploadHandler"], LOGGING_CONFIG=None)
            django.setup(set_prefix=False)

    def see(self, batch):
        return [{n: self.guard(f, k, b) for n, f in self.parsers().items()} for k, b in batch]

    @staticmethod
    def guard(f, kind, body):
        try:
            return f(kind.decode("latin-1"), body)
        except Exception:  # The application answers with an error.
            return None

    def parsers(self):
        both = {"werkzeug": self.werkzeug, "django": self.django}
        return {"multipart": both | {"python-multipart": self.python_multipart, "multipart": self.defnull},
                "form": both | {"parse_qsl": self.parse_qsl}, "json": {"python-json": self.json}, "xml": {"elementtree": self.xml}}[self.fmt]

    @staticmethod
    def environ(kind, body):
        from io import BytesIO
        return {"REQUEST_METHOD": "POST", "PATH_INFO": "/", "SERVER_NAME": "x", "SERVER_PORT": "80", "wsgi.url_scheme": "http", "CONTENT_TYPE": kind, "CONTENT_LENGTH": str(len(body)), "wsgi.input": BytesIO(body)}

    def werkzeug(self, kind, body):
        from werkzeug.wrappers import Request
        r = Request(self.environ(kind, body))
        return {"fields": [[k or "", v] for k, v in r.form.items(multi=True)], "files": [[k or "", f.filename or ""] for k, f in r.files.items(multi=True)]}

    def django(self, kind, body):
        from django.core.handlers.wsgi import WSGIRequest
        r = WSGIRequest(self.environ(kind, body))
        return {"fields": [[k, v] for k, l in r.POST.lists() for v in l], "files": [[k, f.name or ""] for k, l in r.FILES.lists() for f in l]}

    def python_multipart(self, kind, body):
        """As Starlette and FastAPI use it."""
        from python_multipart.multipart import MultipartParser, parse_options_header
        media, options = parse_options_header(kind)
        if media != b"multipart/form-data":
            return None
        out, part = {"fields": [], "files": []}, {}

        def begin():
            part.update(headers=[], name=b"", value=b"", data=b"")

        def header_end():
            part["headers"].append((part["name"].lower(), part["value"]))
            part.update(name=b"", value=b"")

        def headers_finished():
            _, o = parse_options_header(next((v for k, v in reversed(part["headers"]) if k == b"content-disposition"), b""))
            part["options"] = o
            o[b"name"]  # without it the request is refused

        def end():
            o = part["options"]
            if b"filename" in o:
                out["files"].append([o[b"name"].decode("utf-8", "replace"), o[b"filename"].decode("utf-8", "replace")])
            else:
                out["fields"].append([o[b"name"].decode("utf-8", "replace"), part["data"].decode("utf-8", "replace")])
        add = lambda key: lambda data, a, b: part.__setitem__(key, part[key] + data[a:b])
        p = MultipartParser(options[b"boundary"], {"on_part_begin": begin, "on_part_data": add("data"), "on_part_end": end, "on_header_field": add("name"), "on_header_value": add("value"), "on_header_end": header_end, "on_headers_finished": headers_finished})
        p.write(body)
        p.finalize()
        return out

    def defnull(self, kind, body):
        """As Bottle uses it."""
        import multipart
        forms, files = multipart.parse_form_data(self.environ(kind, body), strict=False, ignore_errors=False)
        return {"fields": [[k, v] for k, v in forms.iterallitems()], "files": [[k, f.filename or ""] for k, f in files.iterallitems()]}

    def parse_qsl(self, kind, body):
        from urllib.parse import parse_qsl
        return {"fields": [list(p) for p in parse_qsl(body.decode("utf-8", "replace"), keep_blank_values=True)], "files": []}

    def json(self, kind, body):
        out = []

        def walk(v):
            if isinstance(v, dict):
                for k, x in v.items():
                    out.append(["key", k])
                    walk(x)
            elif isinstance(v, list):
                for x in v:
                    walk(x)
            else:
                out.append(["text" if isinstance(v, str) else "other", v if isinstance(v, str) else json.dumps(v)])
        walk(json.loads(body))
        return {"fields": out, "files": []}

    def xml(self, kind, body):
        import xml.etree.ElementTree as ET
        out = []
        for e in ET.fromstring(body).iter():
            out += [["attr", v] for v in e.attrib.values()] + [["text", t] for t in (e.text, e.tail) if t]
        return {"fields": out, "files": []}


# -------------------------------------------------------------- comparison

# Attacks consist of ASCII. How other characters are decoded, and what stands for
# those that cannot be, differs everywhere and does not matter here.
def ascii(s):
    return re.sub(r"[^\x00-\x7f]+", "\ufffd", s)


def number(s):
    try:
        return float(s)
    except ValueError:
        return s.lower()


def php_name(k):
    """PHP writes `a.b` as `a_b`, ends a name at a zero byte, and makes arrays."""
    return re.sub(r"[^0-9A-Za-z]+", "", k.partition("\0")[0])


def entities(s):
    """`&copy` becomes a sign that is not ASCII. Entities for ASCII are reported by the engine."""
    return re.sub(r"&[A-Za-z]+", lambda m: m[0] if html.unescape(m[0])[0].isascii() else html.unescape(m[0]), s)


# What applications do to names, after the engine showed them as they were sent.
# The reasons are in docs/parsers.md.
NAMES = {
    "php": lambda sent, seen: php_name(sent).startswith(php_name(re.sub(r"\[\d+\]", "", seen))) or not sent and seen.isdigit(),
    "multipart": lambda sent, seen: seen == sent.replace("%22", '"'),
    "werkzeug": lambda sent, seen: seen == sent.replace("%22", '"'),
}
FILES = {
    "django": lambda sent, seen: seen.replace("\ufffd", "") == ascii(entities(sent)).replace("\ufffd", "").replace("\\", "/").rpartition("/")[2].strip(),
    "multipart": lambda sent, seen: seen == sent.replace("%22", '"'),
    "werkzeug": lambda sent, seen: seen == sent.replace("%22", '"'),
}


def same(kind, app, sent, seen):
    sent, seen = ascii(sent), ascii(seen)
    # Without blanks around it, and without the folders.
    return seen in (sent, sent.strip()) or not seen.strip() or kind.get(app, lambda a, b: False)(sent, seen) \
        or kind is FILES and seen == re.split(r"[/\\]", sent)[-1].strip()


def missed(fmt, app, kind, engine, seen):
    """What an application sees and the engine does not tell. None if nothing."""
    if engine["error"] or not seen:
        return None
    if not engine["read"]:
        # The rules see the body as a whole then.
        return None if kind.lower().startswith(b"multipart/mixed") and app == "commons-fileupload" or not (seen["fields"] or seen["files"]) else "not read"
    fields, files = engine["fields"], engine["files"]
    if app == "werkzeug" and fmt == "form":
        # It leaves escapes that are not UTF-8 as they are.
        plain = lambda pairs: [[re.sub(r"%[89A-Fa-f][0-9A-Fa-f]", "\xff", s) for s in p] for p in pairs]
        fields, seen = plain(fields), {"fields": plain(seen["fields"]), "files": []}
    if fmt in ("multipart", "form"):
        values = collections.defaultdict(list)
        for k, v in fields:
            values[ascii(v)].append(k)
        for k, v in seen["fields"]:
            v = ascii(v)
            if not v and any(same(NAMES, app, n, k) for n, _ in fields + files):
                continue
            if v not in values:
                return "value"
            if not any(same(NAMES, app, n, k) for n in values[v]):
                return "name"
        for k, v in seen["files"]:
            if not any(same(NAMES, app, n, k) and same(FILES, app, f, v) for n, f in files + [[n, ""] for n, _ in fields]):
                return "file"
    elif fmt == "json":
        values = {ascii(v) for _, v in fields}
        numbers, names = {number(v) for v in values}, "\n".join(ascii(k) for k, _ in fields)
        for k, v in seen["fields"]:
            if k == "key" and ascii(v) not in names or k == "text" and ascii(v) not in values or k == "other" and v and number(v) not in numbers:
                return k
    else:
        # Parsers have to turn line ends into \n, and blanks in attributes into spaces.
        lines = lambda s: ascii(re.sub(r"[\r\n]+", "\n", s))
        blank = lambda s: re.sub(r"\s+", " ", ascii(s))
        whole = lines("\n".join(v for k, v in fields if k == "text"))
        attrs = {blank(v) for k, v in fields if k == "attr"}
        for k, v in seen["fields"]:
            if k == "text" and lines(v) not in whole or k == "attr" and blank(v) not in attrs:
                return k
    return None


# --------------------------------------------------------------------- run

def work(job):
    try:
        return compare(job)
    except Exception as e:
        # Without the message, which may contain a body. This output is public.
        places = [f"{f.name}:{f.lineno}" for f in traceback.extract_tb(e.__traceback__)]
        print(f"{job[0]}: {type(e).__name__} at {' > '.join(places)}", e if isinstance(e, Ended) else "", flush=True)
        raise


def compare(job):
    fmt, number_of_job, count, o = job
    logging.disable()
    rng = random.Random(f"{o.seed}/{fmt}/{number_of_job}")
    maker, totals, differ, examples = Maker(fmt, rng), collections.Counter(), collections.Counter(), {}
    engine = Pipe([o.engine])
    apps = [Python(fmt), Php(fmt, o.php, o.tmp)]
    if fmt != "xml":
        apps.append(Pipe([o.node, str(HERE / "app.js"), fmt]))
    if fmt != "form":
        apps.append(Pipe([o.java, "-Xshare:auto", "-Xmx256m", "-cp", o.classes, "App", fmt]))
    done = 0
    while done < count:
        batch = [maker.make() for _ in range(min(BATCH, count - done))]
        done += len(batch)
        ours = engine.see(batch)
        totals["bodies"] += len(batch)
        totals["reported by the engine"] += sum(e["error"] for e in ours)
        for app in apps:
            for (kind, body), e, seen in zip(batch, ours, app.see(batch)):
                for name, s in seen.items():
                    if s and (s["fields"] or s["files"]):
                        totals["read by " + name] += 1
                    if what := missed(fmt, name, kind, e, s):
                        differ[name, what] += 1
                        old = examples.setdefault(f"{name} {what}", [])
                        if len(old) < 20:
                            old.append({"type": kind.decode("latin-1"), "body": body.decode("latin-1")[:4000], "engine": e, name: s})
        totals["crashes of PHP"] = apps[1].crashes
    for a in [engine] + apps:
        if hasattr(a, "p"):
            a.p.terminate()
    return fmt, totals, differ, examples


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--count", type=int, default=20000, help="bodies per format")
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--jobs", type=int, default=os.cpu_count())
    p.add_argument("--format", choices=FORMATS, action="append")
    p.add_argument("--details", help="write examples of differences to this file; they may show a way around the rules")
    p.add_argument("--engine", required=True)
    p.add_argument("--classes", required=True, help="class path for Java")
    p.add_argument("--php", default="php-cgi")
    p.add_argument("--node", default="node")
    p.add_argument("--java", default="java")
    o = p.parse_args()
    o.php = shutil.which(o.php) or sys.exit("php-cgi is missing")
    results, failed = {}, 0
    with tempfile.TemporaryDirectory(prefix="parsers-") as o.tmp:
        jobs = [(f, n, o.count // o.jobs + (n < o.count % o.jobs), o) for f in o.format or FORMATS for n in range(o.jobs)]
        with multiprocessing.Pool(o.jobs, maxtasksperchild=1) as pool:
            for fmt, totals, differ, examples in pool.imap_unordered(work, jobs, chunksize=1):
                r = results.setdefault(fmt, (collections.Counter(), collections.Counter(), {}))
                r[0].update(totals)
                r[1].update(differ)
                for k, v in examples.items():
                    r[2].setdefault(k, []).extend(v)
    for fmt, (totals, differ, _) in results.items():
        n = totals.pop("bodies")
        crashes = totals.pop("crashes of PHP", 0)
        print(f"{fmt}: {n} bodies, seed {o.seed}; " + ", ".join(f"{k} {v * 100 // n} %" for k, v in sorted(totals.items())) + (f"; PHP crashed {crashes} times" if crashes else ""))
        for (name, what), c in sorted(differ.items()):
            print(f"  DIFFERENT {name}, {what}: {c}")
        failed += sum(differ.values())
    if o.details:
        Path(o.details).write_text(json.dumps({f: r[2] for f, r in results.items()}, indent=1))
    print(f"{failed} differences")
    sys.exit(failed > 0)


if __name__ == "__main__":
    main()
