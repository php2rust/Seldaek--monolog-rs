<?php
// filter_var($url, FILTER_VALIDATE_URL) for crates/monolog/src/filter_url.rs:
// prints a JSON list of [input, accepted] pairs.
$inputs = [
    'ghost', 'http://github.com/Seldaek/monolog', 'https://example.com', 'HTTP://EXAMPLE.COM',
    'http://', 'http:///path', 'http://-example.com', 'http://example-.com', 'http://ex-ample.com',
    'http://a..b', 'http://.a', 'http://a.', 'http://a-.', 'http://a_b.com', 'http://localhost',
    'http://127.0.0.1', 'http://[::1]', 'http://[::1]:80/x', 'http://[fe80::1%25en0]', 'http://[1::2::3]',
    'http://' . str_repeat('a', 63) . '.com', 'http://' . str_repeat('a', 64) . '.com',
    'http://' . str_repeat('a.', 126) . 'b', 'http://' . str_repeat('a.', 127) . 'b',
    'ftp://example.com', 'ftp:///file', 'mailto:someone@example.com', 'news:comp.lang', 'file:///etc/passwd',
    'foo:bar', 'javascript:alert(1)', '//example.com', '/path', 'example.com', '',
    'http://user:pass@example.com', 'http://us%20er@example.com', 'http://us%2ger@example.com', 'http://us er@example.com',
    'http://user!$&\'()*+,;=@example.com', 'http://example.com/ü', 'http://exämple.com', 'http://example.com/a b',
    'http://example.com/?q={x}|^~[]`<>#%"', 'http://example.com:65535', 'http://example.com:65536', 'http://example.com:abc',
    'https://example.com/path?query=1#fragment', 'http://1.2.3', 'http://a/b', 'custom://host', 'custom://',
    ':ghost:', 'http://exa\\mple.com', 'http://example.com\\', 'urn:isbn:123',
];
$out = [];
foreach ($inputs as $input) {
    $out[] = [$input, filter_var($input, FILTER_VALIDATE_URL) !== false];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
