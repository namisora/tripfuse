<?php
// What PHP applications see, one object per request. A character is a byte.
function bytes($s) { return iconv('ISO-8859-1', 'UTF-8', (string) $s); }
function flat($v, $name, &$out) {
    if (is_array($v)) {
        foreach ($v as $k => $x) { flat($x, $name === null ? (string) $k : $name . '[' . $k . ']', $out); }
    } else { $out[] = [bytes($name), bytes($v)]; }
}
function leaves($v, &$out) {
    if (is_array($v)) {
        foreach ($v as $k => $x) { $out[] = ['key', bytes($k)]; leaves($x, $out); }
    } else { $out[] = [is_string($v) ? 'text' : 'other', bytes(is_string($v) ? $v : json_encode($v))]; }
}
function tree($e, &$out) {
    foreach ($e->attributes as $a) { $out[] = ['attr', bytes($a->value)]; }
    foreach ($e->childNodes as $c) {
        if ($c instanceof DOMElement) { tree($c, $out); }
        elseif ($c instanceof DOMText) { $out[] = ['text', bytes($c->data)]; }
    }
}
$fields = $files = [];
$ok = true;
switch ($_SERVER['QUERY_STRING']) {
case 'json':
    $v = json_decode(file_get_contents('php://input'), true);
    $ok = json_last_error() === 0;
    if ($ok) { leaves($v, $fields); }
    break;
case 'xml':
    $d = new DOMDocument();
    $ok = @$d->loadXML(file_get_contents('php://input') ?: ' ');
    if ($ok) { tree($d->documentElement, $fields); }
    break;
default:
    flat($_POST, null, $fields);
    foreach ($_FILES as $name => $f) {
        $names = [];
        flat($f['name'], $name, $names);
        array_push($files, ...$names);
    }
}
echo json_encode($ok ? ['fields' => $fields, 'files' => $files] : null);
