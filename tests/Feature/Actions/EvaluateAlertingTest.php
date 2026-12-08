<?php

declare(strict_types=1);

use App\Actions\EvaluateAlerting;
use App\Checking\ProbeResult;
use App\Enums\AlertKind;
use App\Enums\MonitorStatus;
use App\Models\MaintenanceWindow;
use App\Models\Monitor;
use App\Models\NotificationChannel;
use App\Notifications\MonitorAlert;
use Illuminate\Support\Facades\Notification;

function failedResult(): ProbeResult
{
    return new ProbeResult(
        success: false,
        connected: false,
        latencyMs: 9,
        httpStatus: 500,
        resolvedIp: null,
        certificateExpiresAt: null,
        message: 'down',
        conditionResults: [],
    );
}

function passedResult(): ProbeResult
{
    return new ProbeResult(
        success: true,
        connected: true,
        latencyMs: 9,
        httpStatus: 200,
        resolvedIp: '1.1.1.1',
        certificateExpiresAt: null,
        message: null,
        conditionResults: [],
    );
}

it('notifies only after the failure threshold', function () {
    Notification::fake();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'consecutive_failures' => 2,
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => false,
    ]);

    EvaluateAlerting::make()->handle($monitor, failedResult());
    Notification::assertNothingSent();

    $monitor->consecutive_failures = 3;
    $monitor->load('notificationChannels');
    EvaluateAlerting::make()->handle($monitor, failedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, fn (MonitorAlert $alert): bool => $alert->kind === AlertKind::Down);
});

it('includes how long the monitor was down on a recovery notification', function () {
    Notification::fake();
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'name' => 'Checkout API',
        'target' => 'https://example.com/health',
        'status' => MonitorStatus::Up,
        'consecutive_successes' => 2,
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => now()->subSeconds(7545),
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), passedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, function (MonitorAlert $alert) use ($channel): bool {
        $mail = $alert->toMail($channel);
        $pagerDuty = $alert->toPagerDuty();

        expect($alert->downtimeSeconds)->toBe(7545)
            ->and($alert->headline())->toBe('Nominal: monitor recovered after 2h 5m')
            ->and($alert->text())->toBe('Nominal: monitor recovered after 2h 5m (Checkout API → https://example.com/health)')
            ->and($alert->toWebhook()['downtime_seconds'])->toBe(7545)
            ->and($mail->subject)->toBe('Nominal: monitor recovered after 2h 5m')
            ->and($mail->introLines)->toContain('Down for: 2h 5m')
            ->and($pagerDuty['payload']['summary'])->toBe('Nominal: monitor recovered after 2h 5m: Checkout API')
            ->and($pagerDuty['payload']['custom_details']['downtime'])->toBe('2h 5m');

        return $alert->kind === AlertKind::Recovered;
    });
});

it('formats recovery downtime from seconds through days', function (int $seconds, string $label) {
    $alert = new MonitorAlert(Monitor::factory()->make(), passedResult(), AlertKind::Recovered, $seconds);

    expect($alert->headline())->toBe('Nominal: monitor recovered after '.$label)
        ->and($alert->toWebhook()['downtime_seconds'])->toBe($seconds);
})->with([
    [0, '0s'],
    [45, '45s'],
    [90, '1m 30s'],
    [3600, '1h'],
    [3661, '1h 1m'],
    [90061, '1d 1h 1m'],
]);

it('omits downtime from alerts that are not recoveries', function (AlertKind $kind) {
    $alert = new MonitorAlert(Monitor::factory()->make(), failedResult(), $kind, 90);

    expect($alert->headline())->not->toContain('after')
        ->and($alert->toWebhook())->not->toHaveKey('downtime_seconds')
        ->and($alert->toMail(new stdClass)->introLines)->not->toContain('Down for: 1m 30s');
})->with([
    AlertKind::Down,
    AlertKind::Reminder,
]);

it('omits downtime when a recovery has no open time', function () {
    $alert = new MonitorAlert(Monitor::factory()->make(), passedResult(), AlertKind::Recovered);

    expect($alert->headline())->toBe('Nominal: monitor recovered')
        ->and($alert->toWebhook())->not->toHaveKey('downtime_seconds');
});

it('sends a recovery notification and resolves the incident', function () {
    Notification::fake();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'consecutive_successes' => 2,
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), passedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, fn (MonitorAlert $alert): bool => $alert->kind === AlertKind::Recovered);
    expect($monitor->fresh()->notificationChannels->first()->pivot->triggered)->toBeFalse();
});

it('does not notify while the monitor is under maintenance', function () {
    Notification::fake();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'consecutive_failures' => 3,
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 1,
        'success_threshold' => 1,
        'send_on_resolved' => true,
        'triggered' => false,
    ]);
    MaintenanceWindow::factory()->withMonitors([$monitor])->create();

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), failedResult());

    Notification::assertNothingSent();
});

it('includes the runbook and tags on down alerts', function () {
    Notification::fake();

    $monitor = Monitor::factory()->create([
        'name' => 'Checkout API',
        'status' => MonitorStatus::Down,
        'consecutive_failures' => 3,
        'description' => 'Owned by payments. Restart the worker pool.',
        'tags' => ['prod', 'critical'],
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => false,
    ]);

    EvaluateAlerting::make()->handle($monitor, failedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, function (MonitorAlert $alert) use ($monitor): bool {
        $payload = $alert->toWebhook();

        expect($alert->text())->toContain('Owned by payments. Restart the worker pool.')
            ->and($payload['monitor']['description'])->toBe('Owned by payments. Restart the worker pool.')
            ->and($payload['monitor']['tags'])->toBe(['prod', 'critical'])
            ->and($payload['monitor']['id'])->toBe($monitor->id);

        return $alert->kind === AlertKind::Down;
    });
});

it('holds recovery until the minimum open time has elapsed', function () {
    Notification::fake();
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'consecutive_successes' => 2,
    ]);
    $channel = NotificationChannel::factory()->create([
        'minimum_open_seconds' => 300,
    ]);
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => now(),
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), passedResult());

    Notification::assertNothingSent();
    $pivot = $monitor->fresh()->notificationChannels->first()->pivot;
    expect($pivot->triggered)->toBeTrue()
        ->and($pivot->triggered_at)->not->toBeNull();
});

it('resolves after the minimum open time has elapsed', function () {
    Notification::fake();
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'consecutive_successes' => 2,
    ]);
    $channel = NotificationChannel::factory()->create([
        'minimum_open_seconds' => 300,
    ]);
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => now()->subSeconds(300),
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), passedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, fn (MonitorAlert $alert): bool => $alert->kind === AlertKind::Recovered);
    $pivot = $monitor->fresh()->notificationChannels->first()->pivot;
    expect($pivot->triggered)->toBeFalse()
        ->and($pivot->triggered_at)->toBeNull();
});

it('does not reopen an alert that is still within the minimum open window', function () {
    Notification::fake();
    $this->freezeTime();

    $openedAt = now()->subSeconds(60);
    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'consecutive_failures' => 3,
    ]);
    $channel = NotificationChannel::factory()->create([
        'minimum_open_seconds' => 300,
    ]);
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => $openedAt,
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), failedResult());

    Notification::assertNothingSent();
    $pivot = $monitor->fresh()->notificationChannels->first()->pivot;
    expect($pivot->triggered)->toBeTrue()
        ->and($pivot->triggered_at?->timestamp)->toBe($openedAt->timestamp);
});

it('resolves immediately when the minimum open time is zero', function () {
    Notification::fake();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'consecutive_successes' => 2,
    ]);
    $channel = NotificationChannel::factory()->create([
        'minimum_open_seconds' => 0,
    ]);
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => now(),
    ]);

    EvaluateAlerting::make()->handle($monitor->fresh(['notificationChannels']), passedResult());

    Notification::assertSentTo($channel, MonitorAlert::class, fn (MonitorAlert $alert): bool => $alert->kind === AlertKind::Recovered);
    expect($monitor->fresh()->notificationChannels->first()->pivot->triggered)->toBeFalse();
});

it('records triggered_at when an alert opens', function () {
    Notification::fake();
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'consecutive_failures' => 3,
    ]);
    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => false,
    ]);

    EvaluateAlerting::make()->handle($monitor, failedResult());

    $pivot = $monitor->fresh()->notificationChannels->first()->pivot;
    expect($pivot->triggered)->toBeTrue()
        ->and($pivot->triggered_at?->timestamp)->toBe(now()->timestamp);
});
