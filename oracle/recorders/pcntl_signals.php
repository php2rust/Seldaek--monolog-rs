<?php
// The signal names SignalHandler::handleSignal() reads from pcntl, for
// crates/monolog/src/pcntl.rs. Needs pcntl: in the php image, run
// docker-php-ext-install pcntl first (PHP_BIN or a shell in the image).
$signals = [];
$pcntl = new ReflectionExtension('pcntl');
foreach ($pcntl->getConstants() as $name => $value) {
    if (substr($name, 0, 3) === 'SIG' && $name[3] !== '_' && \is_int($value)) {
        $signals[$value] = $name;
    }
}
ksort($signals);
echo json_encode($signals, JSON_PRETTY_PRINT), "\n";
