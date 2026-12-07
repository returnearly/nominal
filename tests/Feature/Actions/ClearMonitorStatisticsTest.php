<?php

declare(strict_types=1);

use App\Actions\ClearMonitorStatistics;
use App\Enums\AggregateGranularity;
use App\Enums\MonitorStatus;
use App\Events\MonitorStatusUpdated;
use App\Models\CheckAggregate;
use App\Models\CheckResult;
use App\Models\Monitor;
use App\Models\NotificationChannel;
use App\Models\Probe;
use App\Uptime\MonitorUptime;
use Illuminate\Support\Facades\Event;

it('deletes check history and resets uptime counters for one monitor', function () {
    Event::fake([MonitorStatusUpdated::class]);
    $this->freezeTime();

    $changedAt = now()->subDay();
    $nextCheckAt = now()->addMinutes(5);
    $probe = Probe::factory()->create();
    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'last_checked_at' => now()->subMinute(),
        'next_check_at' => $nextCheckAt,
        'last_status_changed_at' => $changedAt,
        'consecutive_successes' => 4,
        'consecutive_failures' => 2,
        'last_heartbeat_at' => now()->subMinute(),
        'heartbeat_started_at' => now()->subSeconds(20),
    ]);
    $other = Monitor::factory()->create(['status' => MonitorStatus::Up]);

    CheckResult::factory()->count(2)->create([
        'monitor_id' => $monitor->id,
        'probe_id' => $probe->id,
        'success' => false,
        'checked_at' => now()->subMinutes(10),
    ]);
    CheckResult::factory()->create([
        'monitor_id' => $other->id,
        'checked_at' => now()->subMinutes(10),
    ]);
    CheckAggregate::query()->create([
        'monitor_id' => $monitor->id,
        'probe_id' => null,
        'period_start' => now()->subHours(3)->startOfHour(),
        'granularity' => AggregateGranularity::Hour,
        'up_count' => 9,
        'down_count' => 1,
        'avg_latency_ms' => 40,
    ]);
    CheckAggregate::query()->create([
        'monitor_id' => $other->id,
        'probe_id' => null,
        'period_start' => now()->subHours(3)->startOfHour(),
        'granularity' => AggregateGranularity::Hour,
        'up_count' => 3,
        'down_count' => 0,
        'avg_latency_ms' => 20,
    ]);

    $channel = NotificationChannel::factory()->create();
    $monitor->notificationChannels()->attach($channel->id, [
        'failure_threshold' => 3,
        'success_threshold' => 2,
        'send_on_resolved' => true,
        'triggered' => true,
        'triggered_at' => now()->subHour(),
        'last_notified_at' => now()->subMinutes(30),
    ]);

    $cleared = ClearMonitorStatistics::make()->handle($monitor);

    $fresh = $monitor->fresh();
    $pivot = $fresh->notificationChannels()->first()->pivot;

    expect($cleared->status)->toBe(MonitorStatus::Pending)
        ->and($fresh->status)->toBe(MonitorStatus::Pending)
        ->and($fresh->last_checked_at)->toBeNull()
        ->and($fresh->consecutive_successes)->toBe(0)
        ->and($fresh->consecutive_failures)->toBe(0)
        ->and($fresh->last_status_changed_at?->toDateTimeString())->toBe(now()->toDateTimeString())
        ->and($fresh->next_check_at?->toDateTimeString())->toBe($nextCheckAt->toDateTimeString())
        ->and($fresh->last_heartbeat_at?->toDateTimeString())->toBe(now()->subMinute()->toDateTimeString())
        ->and($fresh->heartbeat_started_at?->toDateTimeString())->toBe(now()->subSeconds(20)->toDateTimeString())
        ->and($fresh->name)->toBe($monitor->name)
        ->and($fresh->checkResults)->toHaveCount(0)
        ->and($fresh->checkAggregates)->toHaveCount(0)
        ->and($fresh->uptime())->toEqual(MonitorUptime::empty())
        ->and($pivot->triggered)->toBeFalse()
        ->and($pivot->triggered_at)->toBeNull()
        ->and($pivot->last_notified_at)->toBeNull()
        ->and($other->fresh()->status)->toBe(MonitorStatus::Up)
        ->and($other->checkResults()->count())->toBe(1)
        ->and($other->checkAggregates()->count())->toBe(1);

    Event::assertDispatched(
        MonitorStatusUpdated::class,
        fn (MonitorStatusUpdated $event): bool => $event->monitor->is($monitor)
            && $event->previous === MonitorStatus::Down
            && $event->monitor->status === MonitorStatus::Pending,
    );
});

it('keeps a paused monitor paused and leaves pending monitors unchanged', function (MonitorStatus $status) {
    Event::fake([MonitorStatusUpdated::class]);
    $this->freezeTime();

    $changedAt = now()->subDay();
    $monitor = Monitor::factory()->create([
        'status' => $status,
        'last_checked_at' => now()->subHour(),
        'last_status_changed_at' => $changedAt,
        'consecutive_failures' => 3,
    ]);
    CheckResult::factory()->create([
        'monitor_id' => $monitor->id,
        'checked_at' => now()->subHour(),
    ]);

    ClearMonitorStatistics::make()->handle($monitor);

    $fresh = $monitor->fresh();

    expect($fresh->status)->toBe($status)
        ->and($fresh->last_checked_at)->toBeNull()
        ->and($fresh->consecutive_failures)->toBe(0)
        ->and($fresh->last_status_changed_at?->toDateTimeString())->toBe($changedAt->toDateTimeString())
        ->and($fresh->checkResults)->toHaveCount(0);

    Event::assertNotDispatched(MonitorStatusUpdated::class);
})->with([
    MonitorStatus::Paused,
    MonitorStatus::Pending,
]);

it('bumps the monitor timestamp when only check history changes', function () {
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Pending,
        'last_checked_at' => null,
        'consecutive_successes' => 0,
        'consecutive_failures' => 0,
    ]);
    CheckResult::factory()->create(['monitor_id' => $monitor->id]);
    Monitor::query()->whereKey($monitor->id)->update([
        'updated_at' => now()->subDay(),
    ]);

    ClearMonitorStatistics::make()->handle($monitor->fresh());

    expect($monitor->fresh()->updated_at?->toDateTimeString())->toBe(now()->toDateTimeString())
        ->and($monitor->checkResults()->count())->toBe(0);
});

it('can be run again after statistics are already clear', function () {
    Event::fake([MonitorStatusUpdated::class]);
    $this->freezeTime();

    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'last_checked_at' => now()->subMinute(),
        'consecutive_successes' => 2,
    ]);

    ClearMonitorStatistics::make()->handle($monitor);
    $changedAt = $monitor->fresh()->last_status_changed_at;

    ClearMonitorStatistics::make()->handle($monitor->fresh());

    expect($monitor->fresh()->status)->toBe(MonitorStatus::Pending)
        ->and($monitor->fresh()->last_status_changed_at?->toDateTimeString())->toBe($changedAt?->toDateTimeString());

    Event::assertDispatchedTimes(MonitorStatusUpdated::class, 1);
});
