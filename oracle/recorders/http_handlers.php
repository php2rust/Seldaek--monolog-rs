<?php declare(strict_types=1);
// The requests that monolog/monolog 3.14.0's IFTTT, Loggly, SendGrid and
// Cube handlers make, for crates/monolog/tests/handler/http_handlers_test.rs.
// It needs monolog/monolog with its vendor directory in /app, and the
// sockets extension (`docker-php-ext-install sockets`). curl_setopt(),
// curl_exec() and socket_send() are replaced in the handlers' namespaces,
// as PHP looks up an unqualified function there first, so nothing is sent.
// Prints a JSON object of case name => the requests: url, headers and body
// for curl, or the UDP packet.

namespace Monolog\Handler {
    final class Recorder
    {
        public static array $options = [];
        public static array $requests = [];
    }

    function curl_init(?string $url = null): \CurlHandle
    {
        $ch = \curl_init();
        Recorder::$options[spl_object_id($ch)] = $url === null ? [] : [CURLOPT_URL => $url];

        return $ch;
    }

    function curl_setopt(\CurlHandle $ch, int $option, mixed $value): bool
    {
        Recorder::$options[spl_object_id($ch)][$option] = $value;

        return true;
    }

    function socket_connect(\Socket $socket, string $address, ?int $port = null): bool
    {
        return true;
    }

    function socket_send(\Socket $socket, string $data, int $length, int $flags): int|false
    {
        Recorder::$requests[] = ['udp' => $data, 'length' => $length];

        return $length;
    }
}

namespace Monolog\Handler\Curl {
    use Monolog\Handler\Recorder;

    function curl_exec(\CurlHandle $ch): string|bool
    {
        $options = Recorder::$options[spl_object_id($ch)];
        Recorder::$requests[] = [
            'url' => $options[CURLOPT_URL] ?? null,
            'method' => $options[CURLOPT_CUSTOMREQUEST] ?? (($options[CURLOPT_POST] ?? false) ? 'POST' : null),
            'headers' => $options[CURLOPT_HTTPHEADER] ?? [],
            'body' => $options[CURLOPT_POSTFIELDS] ?? null,
        ];

        return '';
    }
}

namespace {
    require '/app/vendor/autoload.php';

    use Monolog\Formatter\LineFormatter;
    use Monolog\Handler\CubeHandler;
    use Monolog\Handler\IFTTTHandler;
    use Monolog\Handler\LogglyHandler;
    use Monolog\Handler\Recorder;
    use Monolog\Handler\SendGridHandler;
    use Monolog\JsonSerializableDateTimeImmutable;
    use Monolog\Level;
    use Monolog\LogRecord;

    function record(Level $level = Level::Warning, string $message = 'test', array $context = [], string $channel = 'test'): LogRecord
    {
        $datetime = (new JsonSerializableDateTimeImmutable(true))->modify('2022-02-22 00:00:00.123456');

        return new LogRecord($datetime, $channel, $level, $message, $context, ['ip' => '127.0.0.1']);
    }

    function requests(callable $run): array
    {
        Recorder::$requests = [];
        $run();

        return Recorder::$requests;
    }

    $cases = [];

    $cases['ifttt'] = requests(function () {
        (new IFTTTHandler('event', 'secret'))->handle(record(Level::Error, 'Something "bad"', [], 'app'));
    });

    $cases['loggly_single'] = requests(function () {
        (new LogglyHandler('token'))->handle(record(Level::Info, 'one', ['user' => 'x']));
    });
    $cases['loggly_tags'] = requests(function () {
        $handler = new LogglyHandler('token');
        $handler->setTag('first');
        $handler->addTag(['second', 'first', 'third']);
        $handler->handle(record());
        $handler->setTag('');
        $handler->handle(record(Level::Error, 'untagged'));
    });
    $cases['loggly_batch'] = requests(function () {
        $handler = new LogglyHandler('token', Level::Info);
        $handler->handleBatch([record(Level::Debug, 'skipped'), record(Level::Info, 'one'), record(Level::Error, 'two')]);
        $handler->handleBatch([record(Level::Debug, 'skipped')]);
    });

    $cases['sendgrid_text'] = requests(function () {
        $handler = new SendGridHandler(null, 'apikey', 'from@example.com', ['to1@example.com', 'to2@example.com'], 'Subject');
        $handler->setFormatter(new LineFormatter('%message%'));
        $handler->handle(record(Level::Error, 'plain text'));
    });
    // the format decides the content type, not what the message starts with
    foreach (['sendgrid_html' => '<p>%message%</p>', 'sendgrid_html_message' => '%message%'] as $name => $format) {
        $cases[$name] = requests(function () use ($format) {
            $handler = new SendGridHandler('user', 'apikey', 'from@example.com', 'to@example.com', 'Subject', Level::Error, true, 'api.eu.sendgrid.com');
            $handler->setFormatter(new LineFormatter($format));
            $handler->handleBatch([record(Level::Critical, '<b>html</b>'), record(Level::Error, 'second')]);
        });
    }

    $cases['cube_http'] = requests(function () {
        $handler = new CubeHandler('http://localhost:1080');
        $handler->handle(record(Level::Warning, 'test', ['type' => 'custom', 'user' => 'x']));
        $handler->handle(record(Level::Info, 'test', ['n' => 1], 'chan'));
    });
    $cases['cube_udp'] = requests(function () {
        $handler = new CubeHandler('udp://localhost:1180');
        $handler->handle(record(Level::Error, 'test', ['type' => 'custom']));
    });

    $errors = [];
    foreach (['udp://localhost', 'ftp://localhost:21', 'not a url'] as $url) {
        try {
            new CubeHandler($url);
            $errors[$url] = null;
        } catch (\Throwable $e) {
            $errors[$url] = [$e::class, $e->getMessage()];
        }
    }
    $cases['cube_errors'] = $errors;

    echo json_encode($cases, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
}
