<?php
// PHP's error functions for crates/monolog/src/php_error.rs: the E_*
// constants, trigger_error()'s ValueError and the errors each user level
// raises (PHP 8.4 adds a deprecation before E_USER_ERROR).
$constants = [];
foreach (['E_ERROR', 'E_WARNING', 'E_PARSE', 'E_NOTICE', 'E_CORE_ERROR', 'E_CORE_WARNING',
    'E_COMPILE_ERROR', 'E_COMPILE_WARNING', 'E_USER_ERROR', 'E_USER_WARNING', 'E_USER_NOTICE',
    'E_RECOVERABLE_ERROR', 'E_DEPRECATED', 'E_USER_DEPRECATED', 'E_ALL'] as $name) {
    $constants[$name] = constant($name);
}
try {
    trigger_error('x', E_WARNING);
    $valueError = null;
} catch (\ValueError $e) {
    $valueError = $e->getMessage();
}
$raised = [];
foreach ([E_USER_ERROR, E_USER_WARNING, E_USER_NOTICE, E_USER_DEPRECATED] as $level) {
    $errors = [];
    set_error_handler(function (int $code, string $message) use (&$errors): bool {
        $errors[] = [$code, $message];
        return true;
    });
    $result = trigger_error('Foo', $level);
    restore_error_handler();
    $raised[] = [$level, $result, $errors];
}
echo json_encode(['constants' => $constants, 'value_error' => $valueError, 'raised' => $raised],
    JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
