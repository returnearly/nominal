<?php

declare(strict_types=1);

namespace App\GraphQL\Mutations;

use App\Actions\ClearMonitorStatistics as ClearMonitorStatisticsAction;
use App\Models\Monitor;

final class ClearMonitorStatistics
{
    public function __construct(
        private readonly ClearMonitorStatisticsAction $clearMonitorStatistics,
    ) {}

    /**
     * @param  array{monitorId: string}  $args
     */
    public function __invoke(mixed $root, array $args): Monitor
    {
        $monitor = Monitor::query()->findOrFail($args['monitorId']);

        return $this->clearMonitorStatistics->handle($monitor);
    }
}
