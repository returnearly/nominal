<?php

declare(strict_types=1);

use App\Enums\IncidentImpact;
use App\Enums\IncidentStatus;
use App\Enums\MonitorStatus;
use App\Models\Incident;
use App\Models\IncidentUpdate;
use App\Models\MaintenanceWindow;
use App\Models\Monitor;
use App\Models\StatusPage;
use App\Models\User;

it('redirects the app host home page to the admin panel', function () {
    $this->get('/')->assertRedirect('/admin');
});

it('renders a published status page without monitor targets', function () {
    $page = StatusPage::factory()->create([
        'name' => 'Acme Status',
        'headline' => 'Customer services',
        'slug' => 'acme',
        'show_targets' => false,
    ]);
    $monitor = Monitor::factory()->create([
        'name' => 'Internal API',
        'target' => 'https://secret.internal/health',
        'status' => MonitorStatus::Up,
        'tags' => ['core'],
    ]);
    $page->listings()->create([
        'monitor_id' => $monitor->id,
        'public_name' => 'API',
        'sort' => 0,
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Acme Status')
        ->assertSee('Customer services')
        ->assertSee('All systems operational')
        ->assertSee('API')
        ->assertDontSee('Internal API')
        ->assertDontSee('https://secret.internal/health');
});

it('hides unpublished status pages', function () {
    $page = StatusPage::factory()->unpublished()->create(['slug' => 'draft']);

    $this->get('/status/draft')->assertNotFound();
});

it('shows active incidents and their public timeline', function () {
    $page = StatusPage::factory()->create(['slug' => 'acme', 'name' => 'Acme Status']);
    $incident = Incident::factory()->create([
        'status_page_id' => $page->id,
        'title' => 'API latency',
        'status' => IncidentStatus::Investigating,
        'impact' => IncidentImpact::Minor,
    ]);
    IncidentUpdate::factory()->create([
        'incident_id' => $incident->id,
        'status' => IncidentStatus::Investigating,
        'message' => 'We are looking into elevated latency.',
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Active incidents')
        ->assertSee('API latency')
        ->assertSee('We are looking into elevated latency.');

    $this->get('/status/acme/incidents/'.$incident->id)
        ->assertOk()
        ->assertSee('API latency')
        ->assertSee('We are looking into elevated latency.')
        ->assertSee('Investigating');
});

it('lists upcoming maintenance separately from active incidents', function () {
    $page = StatusPage::factory()->create(['slug' => 'acme']);
    Incident::factory()->scheduled()->create([
        'status_page_id' => $page->id,
        'title' => 'Database upgrade',
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Scheduled maintenance')
        ->assertSee('Database upgrade')
        ->assertDontSee('Active incidents');
});

it('requires a password before showing a protected page', function () {
    $page = StatusPage::factory()->passwordProtected('secret')->create([
        'slug' => 'private',
        'name' => 'Private Status',
    ]);

    $this->get('/status/private')
        ->assertOk()
        ->assertSee('This status page is password protected.')
        ->assertDontSee('All systems operational');

    $this->from('/status/private')
        ->post('/status/private/unlock', [
            'password' => 'nope',
            '_token' => csrf_token(),
        ])
        ->assertUnprocessable()
        ->assertSee('That password is incorrect.');

    $this->from('/status/private')
        ->post('/status/private/unlock', [
            'password' => 'secret',
            '_token' => csrf_token(),
        ])
        ->assertRedirect('/status/private');

    $this->get('/status/private')
        ->assertOk()
        ->assertSee('Private Status')
        ->assertSee('All systems operational');
});

it('serves a published page at / on its custom domain', function () {
    config(['app.url' => 'http://nominal.test']);

    $page = StatusPage::factory()->onDomain('status.acme.test')->create([
        'name' => 'Acme Status',
        'slug' => 'acme',
    ]);
    $incident = Incident::factory()->create([
        'status_page_id' => $page->id,
        'title' => 'Edge outage',
    ]);

    $this->get('http://status.acme.test/')
        ->assertOk()
        ->assertSee('Acme Status')
        ->assertSee('Edge outage');

    $this->get('http://status.acme.test/incidents/'.$incident->id)
        ->assertOk()
        ->assertSee('Edge outage');

    $this->get('http://nominal.test/')->assertRedirect('/admin');
});

it('does not serve unpublished custom domains', function () {
    config(['app.url' => 'http://nominal.test']);

    StatusPage::factory()->unpublished()->onDomain('status.acme.test')->create([
        'slug' => 'acme',
    ]);

    $this->get('http://status.acme.test/')->assertNotFound();
    $this->get('http://status.acme.test/admin')->assertNotFound();
    $this->get('http://status.acme.test/status/acme')->assertNotFound();
});

it('serves only that status page on its custom domain', function () {
    config(['app.url' => 'http://nominal.test']);

    $page = StatusPage::factory()->onDomain('status.acme.test')->create([
        'name' => 'Acme Status',
        'slug' => 'acme',
    ]);
    $other = StatusPage::factory()->onDomain('status.other.test')->create([
        'name' => 'Other Status',
        'slug' => 'other',
    ]);
    $incident = Incident::factory()->create([
        'status_page_id' => $page->id,
        'title' => 'Edge outage',
    ]);
    $foreign = Incident::factory()->create([
        'status_page_id' => $other->id,
        'title' => 'Secret incident',
    ]);
    $monitor = Monitor::factory()->create();
    $user = User::factory()->create();

    $this->get('http://status.acme.test/')
        ->assertOk()
        ->assertSee('Acme Status')
        ->assertDontSee('Other Status')
        ->assertDontSee('/admin', false)
        ->assertDontSee('/status/', false);

    $this->get('http://STATUS.ACME.TEST:8443/')
        ->assertOk()
        ->assertSee('Acme Status');

    $this->get('http://status.acme.test/incidents/'.$incident->id)
        ->assertOk()
        ->assertSee('Edge outage');

    $this->get('http://status.acme.test/incidents/'.$foreign->id)
        ->assertNotFound()
        ->assertDontSee('Secret incident');

    $this->get('http://status.acme.test/status/acme')->assertNotFound();
    $this->get('http://status.acme.test/status/other')->assertNotFound();
    $this->get('http://status.acme.test/status/acme/incidents/'.$incident->id)->assertNotFound();
    $this->get('http://status.acme.test/incidents/not-a-uuid')->assertNotFound();
    $this->get('http://status.acme.test/incidents/'.$incident->id.'/edit')->assertNotFound();
    $this->post('http://status.acme.test/')->assertNotFound();
    $this->get('http://status.acme.test/unlock')->assertNotFound();

    $this->get('http://status.other.test/')
        ->assertOk()
        ->assertSee('Other Status')
        ->assertDontSee('Acme Status');

    $this->get('http://status.acme.test/admin')->assertNotFound();
    $this->get('http://status.acme.test/admin/login')->assertNotFound();
    $this->actingAs($user)
        ->get('http://status.acme.test/admin/monitors')
        ->assertNotFound();

    $this->get('http://status.acme.test/metrics')->assertNotFound();
    $this->get('http://status.acme.test/up')->assertNotFound();
    $this->get('http://status.acme.test/embed/badges/'.$monitor->id.'/status.svg')->assertNotFound();
    $this->postJson('http://status.acme.test/graphql', [
        'query' => '{ statusPages { slug } }',
    ])->assertNotFound();
    $this->withToken($user->createToken('graphql')->plainTextToken)
        ->postJson('http://status.acme.test/graphql', [
            'query' => '{ statusPages { slug } }',
        ])
        ->assertNotFound();
    $this->getJson('http://status.acme.test/api/heartbeat/token')->assertNotFound();
    $this->post('http://status.acme.test/livewire/update')->assertNotFound();
    $this->post('http://status.acme.test/broadcasting/auth')->assertNotFound();
});

it('treats a request as a status page host when any host header matches a custom domain', function () {
    config(['app.url' => 'http://nominal.test']);

    StatusPage::factory()->onDomain('status.acme.test')->create();

    $this->withHeader('X-Forwarded-Host', 'nominal.test')
        ->get('http://status.acme.test/admin')
        ->assertNotFound();

    $this->withHeader('X-Forwarded-Host', 'status.acme.test')
        ->get('http://nominal.test/admin')
        ->assertNotFound();
});

it('keeps the application host available when a status page has a custom domain', function () {
    config(['app.url' => 'http://nominal.test']);

    StatusPage::factory()->onDomain('status.acme.test')->create([
        'name' => 'Acme Status',
        'slug' => 'acme',
    ]);
    StatusPage::factory()->create([
        'name' => 'Other Status',
        'slug' => 'other',
    ]);

    $this->get('http://nominal.test/')
        ->assertRedirect('/admin');

    $this->get('http://nominal.test/status/acme')
        ->assertOk()
        ->assertSee('Acme Status');

    $this->get('http://nominal.test/status/other')
        ->assertOk()
        ->assertSee('Other Status');

    $this->get('http://nominal.test/up')->assertOk();

    $this->get('http://monitoring.test/admin')->assertRedirect();
    $this->get('http://monitoring.test/status/other')
        ->assertOk()
        ->assertSee('Other Status');
});

it('accepts the status page password on its custom domain', function () {
    config(['app.url' => 'http://nominal.test']);

    StatusPage::factory()->passwordProtected('secret')->onDomain('status.acme.test')->create([
        'name' => 'Private Status',
        'slug' => 'private',
    ]);

    $this->get('http://status.acme.test/')
        ->assertOk()
        ->assertSee('This status page is password protected.')
        ->assertDontSee('All systems operational');

    $this->from('http://status.acme.test/')
        ->post('http://status.acme.test/unlock', [
            'password' => 'nope',
            '_token' => csrf_token(),
        ])
        ->assertUnprocessable()
        ->assertSee('That password is incorrect.');

    $this->from('http://status.acme.test/')
        ->post('http://status.acme.test/unlock', [
            'password' => 'secret',
            '_token' => csrf_token(),
        ])
        ->assertRedirect('/');

    $this->get('http://status.acme.test/')
        ->assertOk()
        ->assertSee('Private Status')
        ->assertSee('All systems operational');

    $this->get('http://status.acme.test/admin')->assertNotFound();
    $this->get('http://status.acme.test/status/private')->assertNotFound();
});

it('shows monitors under an active maintenance window', function () {
    $page = StatusPage::factory()->create(['slug' => 'acme']);
    $monitor = Monitor::factory()->create([
        'name' => 'Payments API',
        'status' => MonitorStatus::Down,
        'tags' => ['core'],
    ]);
    $page->listings()->create([
        'monitor_id' => $monitor->id,
        'public_name' => 'API',
        'sort' => 0,
    ]);
    MaintenanceWindow::factory()->withMonitors([$monitor])->create([
        'title' => 'Database upgrade',
        'message' => 'Upgrading Postgres.',
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Under maintenance')
        ->assertSee('Maintenance')
        ->assertSee('Database upgrade')
        ->assertSee('Upgrading Postgres.')
        ->assertSee('API')
        ->assertDontSee('Major outage')
        ->assertDontSee('Partial outage');
});

it('does not treat a down monitor as an outage while it is under maintenance', function () {
    $page = StatusPage::factory()->create(['slug' => 'acme']);
    $monitor = Monitor::factory()->create(['status' => MonitorStatus::Down]);
    $page->listings()->create([
        'monitor_id' => $monitor->id,
        'sort' => 0,
    ]);
    MaintenanceWindow::factory()->forAll()->create([
        'title' => 'Site-wide maintenance',
        'message' => 'All checks paused.',
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Under maintenance')
        ->assertSee('Site-wide maintenance')
        ->assertSee('All checks paused.')
        ->assertDontSee('Major outage');
});

it('lists upcoming maintenance windows separately from active ones', function () {
    $page = StatusPage::factory()->create(['slug' => 'acme']);
    $monitor = Monitor::factory()->create(['status' => MonitorStatus::Up]);
    $page->listings()->create([
        'monitor_id' => $monitor->id,
        'sort' => 0,
    ]);
    MaintenanceWindow::factory()->scheduled()->withMonitors([$monitor])->create([
        'title' => 'Cluster upgrade',
        'message' => 'Brief failover window.',
    ]);

    $this->get('/status/acme')
        ->assertOk()
        ->assertSee('Scheduled maintenance')
        ->assertSee('Cluster upgrade')
        ->assertSee('Brief failover window.')
        ->assertSee('All systems operational')
        ->assertDontSee('>Maintenance</h2>', escape: false);
});
