<?php

declare(strict_types=1);

use Illuminate\Support\Env;
use Sentry\ClientBuilder;
use Sentry\Event;
use Sentry\SentrySdk;
use Sentry\State\Hub;
use Sentry\Transport\Result;
use Sentry\Transport\ResultStatus;
use Sentry\Transport\TransportInterface;

afterEach(function () {
    putenv('SENTRY_LARAVEL_DSN=');
    putenv('SENTRY_DSN=');
    $_ENV['SENTRY_LARAVEL_DSN'] = '';
    $_ENV['SENTRY_DSN'] = '';
    $_SERVER['SENTRY_LARAVEL_DSN'] = '';
    $_SERVER['SENTRY_DSN'] = '';

    // Laravel's env repository is immutable for the process. Drop it so the
    // next test boots against the phpunit values again.
    Env::enablePutenv();
});

it('does not report exceptions when the sentry dsn is unset', function () {
    expect(config('sentry.dsn'))->toBeEmpty()
        ->and(app('sentry')->getClient()->getOptions()->getDsn())->toBeNull();

    $transport = new CapturingSentryTransport;
    SentrySdk::setCurrentHub(new Hub(ClientBuilder::create([
        'dsn' => 'https://public@sentry.example/1',
    ])->setTransport($transport)->getClient()));

    report(new RuntimeException('should stay local'));

    expect($transport->events)->toBe([]);
});

it('reports exceptions when SENTRY_LARAVEL_DSN is set', function () {
    bootSentryWithDsn(laravelDsn: 'https://public@sentry.example/1');

    $dsn = app('sentry')->getClient()->getOptions()->getDsn();

    expect($dsn)->not->toBeNull()
        ->and($dsn->getPublicKey())->toBe('public')
        ->and($dsn->getProjectId())->toBe('1');

    $transport = new CapturingSentryTransport;
    SentrySdk::setCurrentHub(new Hub(ClientBuilder::create([
        'dsn' => 'https://public@sentry.example/1',
    ])->setTransport($transport)->getClient()));

    report(new RuntimeException('sentry optional test'));

    expect($transport->events)->toHaveCount(1)
        ->and($transport->events[0]->getExceptions()[0]->getType())->toBe(RuntimeException::class)
        ->and($transport->events[0]->getExceptions()[0]->getValue())->toBe('sentry optional test');
});

it('reports exceptions when only SENTRY_DSN is set', function () {
    bootSentryWithDsn(dsn: 'https://public@sentry.example/2');

    $configured = app('sentry')->getClient()->getOptions()->getDsn();

    expect($configured)->not->toBeNull()
        ->and($configured->getProjectId())->toBe('2');

    $transport = new CapturingSentryTransport;
    SentrySdk::setCurrentHub(new Hub(ClientBuilder::create([
        'dsn' => 'https://public@sentry.example/2',
    ])->setTransport($transport)->getClient()));

    report(new RuntimeException('fallback dsn'));

    expect($transport->events)->toHaveCount(1)
        ->and($transport->events[0]->getExceptions()[0]->getValue())->toBe('fallback dsn');
});

function bootSentryWithDsn(?string $laravelDsn = null, ?string $dsn = null): void
{
    Env::enablePutenv();

    foreach (['SENTRY_LARAVEL_DSN' => $laravelDsn, 'SENTRY_DSN' => $dsn] as $key => $value) {
        if ($value === null) {
            putenv($key);
            unset($_ENV[$key], $_SERVER[$key]);

            continue;
        }

        putenv($key.'='.$value);
        $_ENV[$key] = $value;
        $_SERVER[$key] = $value;
    }

    test()->refreshApplication();
}

final class CapturingSentryTransport implements TransportInterface
{
    /** @var list<Event> */
    public array $events = [];

    public function send(Event $event): Result
    {
        $this->events[] = $event;

        return new Result(ResultStatus::success(), $event);
    }

    public function close(?int $timeout = null): Result
    {
        return new Result(ResultStatus::success());
    }
}
