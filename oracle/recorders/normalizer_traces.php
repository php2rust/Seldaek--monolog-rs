<?php declare(strict_types=1);
// Exceptions with the traces PHP gives them in the NormalizerFormatterTest
// cases that need PHP's own traces, for
// crates/monolog/tests/formatter/normalizer_formatter_test.rs. It needs
// monolog/monolog 3.12.1 with its vendor directory in /app (the tests
// directory holds Fixtures/InternalFrameClosure.php). Prints a JSON object
// of case name => the exception (class, message, code, file, line, trace
// without arguments, previous), the formatter settings, and what
// normalizeValue(['exception' => $e])['exception'] gives.
namespace Monolog\Formatter;

require '/app/vendor/autoload.php';

class TestInfoLeak
{
    public function __toString()
    {
        return 'Sensitive information';
    }
}

class TestFooNorm
{
    public $foo = 'fooValue';
}

class TestInternalFrame
{
    public static function boom(): void
    {
        throw new \RuntimeException('Thrown');
    }

    public function viaClosure(): void
    {
        array_map(function (): void {
            throw new \RuntimeException('Thrown from a closure');
        }, [1]);
    }
}

function throwFromAPlainFunction(): void
{
    throw new \RuntimeException('Thrown');
}

final class Thrower
{
    public function throwHelper($arg)
    {
        throw new \RuntimeException('Thrown');
    }

    public function callUserFunc(): \Throwable
    {
        try {
            $arg = new TestInfoLeak;
            \call_user_func([$this, 'throwHelper'], $arg, $dt = new \DateTime());
        } catch (\Exception $e) {
        }

        return $e;
    }

    public function withArgs(): \Throwable
    {
        try {
            $resource = fopen('php://memory', 'rw+');
            fwrite($resource, 'test_resource');
            $wrappedResource = new TestFooNorm;
            $wrappedResource->foo = $resource;
            $arr = [$wrappedResource, $resource];
            usort($arr, function ($a, $b) {
                throw new \ErrorException('Foo');
            });
        } catch (\Throwable $e) {
        }

        return $e;
    }

    public function deepTrace(): \Exception
    {
        $createException = function (int $depth) use (&$createException): \Exception {
            if ($depth <= 0) {
                return new \RuntimeException('Test exception with deep trace');
            }

            return $createException($depth - 1);
        };

        return $createException(3);
    }
}

function caught(callable $callable): \Throwable
{
    try {
        $callable();
    } catch (\Throwable $e) {
        return $e;
    }
    throw new \LogicException('nothing thrown');
}

function exception(\Throwable $e): array
{
    $trace = [];
    foreach ($e->getTrace() as $frame) {
        unset($frame['args']);
        $trace[] = $frame;
    }

    return [
        'class' => $e::class,
        'message' => $e->getMessage(),
        'code' => $e->getCode(),
        'file' => $e->getFile(),
        'line' => $e->getLine(),
        'trace' => $trace,
        'previous' => $e->getPrevious() ? exception($e->getPrevious()) : null,
    ];
}

$thrower = new Thrower;
$fileScopeClosure = require '/app/tests/Monolog/Formatter/Fixtures/InternalFrameClosure.php';
$anonymous = new class {
    public function boom(): void
    {
        throw new \RuntimeException('Thrown from an anonymous class');
    }
};
$anonymousClosure = new class {
    public function boom(): void
    {
        array_map(static function (): void {
            throw new \RuntimeException('Thrown from a closure in an anonymous class');
        }, [1]);
    }
};

// case => [exception, base path, max trace length]
$cases = [
    'testExceptionTraceDoesNotLeakCallUserFuncArgs' => [$thrower->callUserFunc(), null, null],
    'testExceptionTraceIsNotEmptiedByFramesWithoutFileAndLine' => [caught(fn () => array_map([TestInternalFrame::class, 'boom'], [1])), null, 1],
    'testExceptionTraceOnlyStripsTheBasePathOnceFromFramesWithoutFileAndLine' => [caught(fn () => array_map($fileScopeClosure, [1])), DIRECTORY_SEPARATOR, null],
    'testExceptionTraceReportsAClosureCalledByAnInternalFunctionWithItsClass' => [caught(fn () => (new TestInternalFrame)->viaClosure()), null, null],
    'testExceptionTraceReportsFramesWithoutFileAndLine' => [caught(fn () => array_map([TestInternalFrame::class, 'boom'], [1])), null, null],
    'testExceptionTraceReportsFramesWithoutFileAndLineOrClass' => [caught(fn () => array_map(__NAMESPACE__.'\\throwFromAPlainFunction', [1])), null, null],
    'testExceptionTraceStripsTheAnonymousClassDeclarationSite' => [caught(fn () => array_map([$anonymous, 'boom'], [1])), null, null],
    'testExceptionTraceStripsTheAnonymousClassDeclarationSiteFromClosureNames' => [caught(fn () => $anonymousClosure->boom()), null, null],
    'testExceptionTraceStripsTheBasePathFromFramesWithoutFileAndLine' => [caught(fn () => array_map($fileScopeClosure, [1])), '/app', null],
    'testExceptionTraceWithArgs' => [$thrower->withArgs(), null, null],
    'testMaxTraceLengthWithBasePath' => [$thrower->deepTrace(), __DIR__, 3],
    'testMaxTraceLengthWithPreviousException' => [new \LogicException('Main exception', 0, new \RuntimeException('Previous exception')), null, 1],
];

$out = [];
foreach ($cases as $name => [$e, $basePath, $maxTraceLength]) {
    $formatter = new NormalizerFormatter();
    if ($basePath !== null) {
        $formatter->setBasePath($basePath);
    }
    if ($maxTraceLength !== null) {
        $formatter->setMaxTraceLength($maxTraceLength);
    }
    $out[$name] = [
        'exception' => exception($e),
        'base_path' => $basePath,
        'max_trace_length' => $maxTraceLength,
        'formatted' => $formatter->normalizeValue(['exception' => $e])['exception'],
    ];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
