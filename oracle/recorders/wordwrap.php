<?php
// wordwrap($text, $width) (break "\n", no cut) for crates/monolog/src/wordwrap.rs:
// prints a JSON list of [text, width, wrapped] triples.
$texts = [
    '', 'a', 'The quick brown fox sat over the lazy dog', 'A very long woooooooooooord.',
    'A very long woooooooooooooooooord. and something', "line one\nline two is a bit longer than this",
    "Foo\nBar\r\n\r\nBaz", 'two  spaces  between  words  here', '   leading spaces and trailing   ',
    'exactly ten', 'abcdefghij abcdefghij', 'abcdefghijk', "x\n\n\ny z", 'word ' . str_repeat('w', 30) . ' end',
    str_repeat('ab ', 40), "tab\tseparated\twords are not spaces", 'ünïcödé wörds are bytes here',
    '[2026-01-01T00:00:00.000000+00:00] test.ERROR: Foo Bar  Baz [] []' . "\n",
];
$out = [];
foreach ($texts as $text) {
    foreach ([1, 5, 10, 20, 70] as $width) {
        $out[] = [$text, $width, wordwrap($text, $width)];
    }
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
