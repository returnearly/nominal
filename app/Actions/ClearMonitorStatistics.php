<?php

declare(strict_types=1);

namespace App\Actions;

use App\Enums\MonitorStatus;
use App\Events\MonitorStatusUpdated;
use App\Models\Monitor;
use Illuminate\Broadcasting\BroadcastException;
use Illuminate\Support\Facades\DB;
use ReturnEarly\ActionsPattern\Interfaces\ActionsPatternInterface;
use ReturnEarly\ActionsPattern\Traits\ActionsPattern;

final readonly class ClearMonitorStatistics implements ActionsPatternInterface
{
    use ActionsPattern;

    public function handle(Monitor $monitor): Monitor
    {
        $previous = $monitor->status;

        DB::transaction(function () use ($monitor): void {
            $monitor->checkResults()->delete();
            $monitor->checkAggregates()->delete();

            $monitor->notificationChannels()->newPivotQuery()->update([
                'triggered' => false,
                'triggered_at' => null,
                'last_notified_at' => null,
            ]);

            $monitor->consecutive_successes = 0;
            $monitor->consecutive_failures = 0;
            $monitor->last_checked_at = null;

            if (in_array($monitor->status, [MonitorStatus::Up, MonitorStatus::Down], true)) {
                $monitor->status = MonitorStatus::Pending;
                $monitor->last_status_changed_at = now();
            }

            $monitor->save();
        });

        if ($previous !== $monitor->status) {
            $this->broadcast($monitor, $previous);
        }

        return $monitor;
    }

    private function broadcast(Monitor $monitor, MonitorStatus $previous): void
    {
        try {
            MonitorStatusUpdated::dispatch($monitor, $previous);
        } catch (BroadcastException $exception) {
            report($exception);
        }
    }
}
