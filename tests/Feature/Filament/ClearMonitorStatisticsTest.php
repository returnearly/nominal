<?php

declare(strict_types=1);

use App\Enums\MonitorStatus;
use App\Filament\Resources\Monitors\Pages\ViewMonitor;
use App\Models\CheckResult;
use App\Models\Monitor;
use App\Models\User;
use Filament\Actions\Action;
use Filament\Actions\ActionGroup;
use Filament\Support\Icons\Heroicon;
use Livewire\Livewire;

it('keeps frequent actions as buttons and puts the rest under a cog', function () {
    $user = User::factory()->create();
    $monitor = Monitor::factory()->create(['status' => MonitorStatus::Up]);

    $component = Livewire::actingAs($user)
        ->test(ViewMonitor::class, ['record' => $monitor->getRouteKey()]);

    $header = collect($component->instance()->getCachedHeaderActions());

    expect($header->map(fn (Action|ActionGroup $action): string => $action instanceof Action ? $action->getName() : 'more')->all())
        ->toBe(['checkNow', 'pause', 'resume', 'edit', 'more']);

    $group = $header->last();

    expect($group)->toBeInstanceOf(ActionGroup::class)
        ->and($group->getIcon())->toBe(Heroicon::OutlinedCog6Tooth)
        ->and($group->getTooltip())->toBe('More actions')
        ->and(array_keys($group->getFlatActions()))->toBe([
            'startMaintenance',
            'endMaintenance',
            'duplicate',
            'clearStatistics',
        ]);

    $component
        ->assertActionVisible('checkNow')
        ->assertActionVisible('pause')
        ->assertActionVisible('clearStatistics')
        ->assertSee('Clear statistics');
});

it('asks for confirmation before clearing statistics', function () {
    $user = User::factory()->create();
    $monitor = Monitor::factory()->create(['status' => MonitorStatus::Up]);
    CheckResult::factory()->create(['monitor_id' => $monitor->id]);

    Livewire::actingAs($user)
        ->test(ViewMonitor::class, ['record' => $monitor->getRouteKey()])
        ->mountAction('clearStatistics')
        ->assertMountedActionModalSee('Clear statistics?')
        ->assertMountedActionModalSee('check history')
        ->assertMountedActionModalSee('uptime')
        ->assertMountedActionModalSee('Clear statistics');

    expect($monitor->checkResults()->count())->toBe(1)
        ->and($monitor->fresh()->status)->toBe(MonitorStatus::Up);
});

it('clears statistics from the monitor view', function () {
    $user = User::factory()->create();
    $monitor = Monitor::factory()->create([
        'status' => MonitorStatus::Down,
        'last_checked_at' => now()->subMinute(),
        'consecutive_failures' => 2,
    ]);
    CheckResult::factory()->create([
        'monitor_id' => $monitor->id,
        'success' => false,
    ]);

    Livewire::actingAs($user)
        ->test(ViewMonitor::class, ['record' => $monitor->getRouteKey()])
        ->callAction('clearStatistics')
        ->assertNotified('Statistics cleared')
        ->assertDispatched('monitors-updated');

    $fresh = $monitor->fresh();

    expect($fresh->status)->toBe(MonitorStatus::Pending)
        ->and($fresh->last_checked_at)->toBeNull()
        ->and($fresh->checkResults)->toHaveCount(0);
});
