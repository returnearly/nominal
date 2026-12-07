<?php

declare(strict_types=1);

use App\Enums\MonitorStatus;
use App\Models\CheckResult;
use App\Models\Monitor;

it('clears a monitor\'s check history and uptime', function () {
    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Up,
        'last_checked_at' => now(),
        'consecutive_successes' => 3,
    ]);
    CheckResult::factory()->create([
        'monitor_id' => $monitor->id,
        'success' => true,
        'checked_at' => now()->subMinute(),
    ]);

    $cleared = graphql('
        mutation ($monitorId: ID!) {
            clearMonitorStatistics(monitorId: $monitorId) {
                status
                last_checked_at
                consecutive_successes
                consecutive_failures
                uptime {
                    oneHour
                    twentyFourHours
                    sevenDays
                    thirtyDays
                    ninetyDays
                }
                checks { id }
            }
        }
    ', ['monitorId' => $monitor->id])->assertSuccessful()
        ->json('data.clearMonitorStatistics');

    expect($cleared['status'])->toBe('Pending')
        ->and($cleared['last_checked_at'])->toBeNull()
        ->and($cleared['consecutive_successes'])->toBe(0)
        ->and($cleared['consecutive_failures'])->toBe(0)
        ->and($cleared['uptime'])->toBe([
            'oneHour' => null,
            'twentyFourHours' => null,
            'sevenDays' => null,
            'thirtyDays' => null,
            'ninetyDays' => null,
        ])
        ->and($cleared['checks'])->toBe([])
        ->and($monitor->fresh()->status)->toBe(MonitorStatus::Pending)
        ->and($monitor->checkResults()->count())->toBe(0);
});
