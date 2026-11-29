<?php

declare(strict_types=1);

use App\Enums\IncidentImpact;
use App\Enums\IncidentStatus;
use App\Filament\Resources\Incidents\IncidentResource;
use App\Filament\Resources\Incidents\Pages\CreateIncident;
use App\Filament\Resources\Incidents\Pages\EditIncident;
use App\Filament\Resources\Incidents\Pages\ListIncidents;
use App\Models\Incident;
use App\Models\IncidentUpdate;
use App\Models\Monitor;
use App\Models\StatusPage;
use App\Models\User;
use Illuminate\Support\Str;
use Livewire\Livewire;

it('links incidents in the admin navigation', function () {
    $user = User::factory()->create();

    $this->actingAs($user)
        ->get('/admin/monitors')
        ->assertOk()
        ->assertSee(IncidentResource::getUrl(), false);

    $this->actingAs($user)
        ->get(IncidentResource::getUrl())
        ->assertOk()
        ->assertSee('Incidents');
});

it('lists incidents without opening a status page', function () {
    $user = User::factory()->create();
    $page = StatusPage::factory()->create(['name' => 'Acme Status']);
    $incident = Incident::factory()->create([
        'status_page_id' => $page->id,
        'title' => 'API latency',
    ]);

    Livewire::actingAs($user)
        ->test(ListIncidents::class)
        ->loadTable()
        ->assertCanSeeTableRecords([$incident])
        ->assertSee('API latency')
        ->assertSee('Acme Status');
});

it('opens the create incident page when monitors store tags', function () {
    $user = User::factory()->create();
    $page = StatusPage::factory()->create();
    $monitor = Monitor::factory()->create([
        'name' => 'Payments API',
        'tags' => ['prod', 'api'],
    ]);
    $page->listings()->create(['monitor_id' => $monitor->id, 'sort' => 0]);

    expect($monitor->fresh()?->tags)->toBe(['prod', 'api'])
        ->and(Monitor::query()->tagged('prod')->whereKey($monitor->id)->exists())->toBeTrue();

    Livewire::actingAs($user)
        ->test(CreateIncident::class)
        ->fillForm([
            'status_page_id' => $page->id,
        ])
        ->assertSee('Payments API');
});

it('creates an incident from the incidents page', function () {
    $user = User::factory()->create();
    $page = StatusPage::factory()->create(['name' => 'Acme Status', 'slug' => 'acme']);
    $monitor = Monitor::factory()->create(['name' => 'Payments API']);
    $page->listings()->create(['monitor_id' => $monitor->id, 'sort' => 0]);

    Livewire::actingAs($user)
        ->test(CreateIncident::class)
        ->fillForm([
            'status_page_id' => $page->id,
            'title' => 'API latency',
            'status' => IncidentStatus::Investigating->value,
            'impact' => IncidentImpact::Minor->value,
            'started_at' => now()->subMinutes(5)->toDateTimeString(),
            'monitors' => [$monitor->id],
            'updates' => [
                [
                    'status' => IncidentStatus::Investigating->value,
                    'posted_at' => now()->subMinutes(5)->toDateTimeString(),
                    'message' => 'We are investigating elevated latency.',
                ],
            ],
        ])
        ->call('create')
        ->assertHasNoFormErrors();

    $incident = Incident::query()->where('title', 'API latency')->first();

    expect($incident)->not->toBeNull()
        ->and($incident?->status_page_id)->toBe($page->id)
        ->and($incident?->status)->toBe(IncidentStatus::Investigating)
        ->and($incident?->impact)->toBe(IncidentImpact::Minor)
        ->and($incident?->updates)->toHaveCount(1)
        ->and($incident?->updates->first()?->message)->toBe('We are investigating elevated latency.')
        ->and($incident?->monitors->pluck('id')->all())->toBe([$monitor->id]);

    $this->actingAs($user)
        ->get('/status/acme')
        ->assertOk()
        ->assertSee('API latency')
        ->assertSee('We are investigating elevated latency.');
});

it('rejects an incident that does not belong to a status page', function () {
    $user = User::factory()->create();
    StatusPage::factory()->create();

    Livewire::actingAs($user)
        ->test(CreateIncident::class)
        ->fillForm([
            'status_page_id' => (string) Str::uuid(),
            'title' => 'API latency',
            'status' => IncidentStatus::Investigating->value,
            'impact' => IncidentImpact::Minor->value,
            'started_at' => now()->toDateTimeString(),
            'updates' => [
                [
                    'status' => IncidentStatus::Investigating->value,
                    'posted_at' => now()->toDateTimeString(),
                    'message' => 'We are investigating elevated latency.',
                ],
            ],
        ])
        ->call('create')
        ->assertHasFormErrors(['status_page_id']);

    expect(Incident::query()->where('title', 'API latency')->exists())->toBeFalse();
});

it('edits an incident from the incidents page', function () {
    $user = User::factory()->create();
    $page = StatusPage::factory()->create(['name' => 'Acme Status']);
    $incident = Incident::factory()->create([
        'status_page_id' => $page->id,
        'title' => 'API latency',
        'status' => IncidentStatus::Investigating,
        'impact' => IncidentImpact::Minor,
    ]);
    IncidentUpdate::factory()->create([
        'incident_id' => $incident->id,
        'status' => IncidentStatus::Investigating,
        'message' => 'We are investigating elevated latency.',
    ]);

    Livewire::actingAs($user)
        ->test(EditIncident::class, ['record' => $incident->getRouteKey()])
        ->fillForm(['title' => 'API latency worse'])
        ->call('save')
        ->assertHasNoFormErrors();

    $fresh = $incident->fresh();

    expect($fresh?->title)->toBe('API latency worse')
        ->and($fresh?->updates)->toHaveCount(1)
        ->and($fresh?->updates->first()?->message)->toBe('We are investigating elevated latency.');
});
