<?php
// The item payloads that rollbar/rollbar 4.2.1's RollbarLogger sends,
// for crates/monolog/src/handler/rollbar_api_logger.rs. It needs
// rollbar/rollbar in /app/vendor (`composer require rollbar/rollbar:4.2.1`
// in /app). Prints a JSON object of case name => payload, without the
// fields that change from run to run or with the host (timestamp,
// platform, request, server, uuid, notifier).
require '/app/vendor/autoload.php';

use Rollbar\Payload\EncodedPayload;
use Rollbar\Response;
use Rollbar\Senders\SenderInterface;

final class RecordingSender implements SenderInterface
{
    public array $payloads = [];

    public function send(EncodedPayload $payload, string $accessToken): Response
    {
        $data = json_decode($payload->encoded(), true);
        foreach (['timestamp', 'platform', 'request', 'server', 'uuid', 'notifier'] as $key) {
            unset($data['data'][$key]);
        }
        $this->payloads[] = $data;

        return new Response(200, ['err' => 0], 'uuid');
    }

    public function sendBatch(array $batch, string $accessToken): void
    {
        foreach ($batch as $payload) {
            $this->send($payload, $accessToken);
        }
    }

    public function wait(string $accessToken, int $max): void
    {
    }

    public function requireAccessToken(): bool
    {
        return true;
    }

    public function toString(): string
    {
        return 'recording';
    }
}

function thrower(?Throwable $previous = null)
{
    throw new RuntimeException('boom', 3, $previous);
}

$out = [];
$record = function (string $name, string $level, $toLog, array $context) use (&$out) {
    $sender = new RecordingSender();
    $logger = new Rollbar\RollbarLogger([
        'access_token' => 'ad865e76e7fb496fab096ac07b1dbabb',
        'environment' => 'test',
        'sender' => $sender,
    ]);
    $logger->log($level, $toLog, $context);
    $out[$name] = $sender->payloads[0];
};

$record('message', 'warning', 'A message', [
    'foo' => 'bar', 'nested' => ['a' => 1, 'b' => [true, null, 1.5]],
    'level' => 'warning', 'monolog_level' => 'WARNING', 'channel' => 'test', 'datetime' => '1700000000',
]);
$record('empty_context', 'info', 'Hello', []);
try {
    thrower();
} catch (RuntimeException $e) {
    $record('exception', 'error', $e, ['level' => 'error', 'channel' => 'app']);
}
try {
    thrower(new LogicException('first'));
} catch (RuntimeException $e) {
    $record('exception_with_previous', 'critical', $e, ['level' => 'critical']);
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
