<?php

declare(strict_types=1);

namespace App\Http\Middleware;

use App\Models\StatusPage;
use Closure;
use Illuminate\Http\Request;
use Illuminate\Support\Str;
use Symfony\Component\HttpFoundation\Response;

final readonly class RestrictStatusPageHost
{
    /**
     * A custom domain serves only its status page.
     *
     * @param  Closure(Request): Response  $next
     */
    public function handle(Request $request, Closure $next): Response
    {
        if (! $this->isStatusPageHost($request)) {
            return $next($request);
        }

        abort_unless($this->isStatusPageRequest($request), 404);

        return $next($request);
    }

    private function isStatusPageHost(Request $request): bool
    {
        $domains = [];

        foreach ($this->hosts($request) as $host) {
            if (StatusPage::hostMatchesApp($host)) {
                continue;
            }

            $domain = StatusPage::normalizeDomain($host);

            if ($domain !== null) {
                $domains[$domain] = true;
            }
        }

        if ($domains === []) {
            return false;
        }

        return StatusPage::query()->whereIn('custom_domain', array_keys($domains))->exists();
    }

    /**
     * @return list<string>
     */
    private function hosts(Request $request): array
    {
        $hosts = [$request->getHost()];

        foreach (['Host', 'X-Forwarded-Host'] as $header) {
            $value = $request->headers->get($header);

            if (! is_string($value) || $value === '') {
                continue;
            }

            foreach (explode(',', $value) as $host) {
                $host = trim($host);

                if ($host !== '') {
                    $hosts[] = $host;
                }
            }
        }

        return $hosts;
    }

    private function isStatusPageRequest(Request $request): bool
    {
        $path = $request->path();

        if ($path === '/' && ($request->isMethod('GET') || $request->isMethod('HEAD'))) {
            return true;
        }

        if ($path === 'unlock' && $request->isMethod('POST')) {
            return true;
        }

        if (! $request->isMethod('GET') && ! $request->isMethod('HEAD')) {
            return false;
        }

        if (! str_starts_with($path, 'incidents/')) {
            return false;
        }

        $incident = substr($path, strlen('incidents/'));

        return ! str_contains($incident, '/') && Str::isUuid($incident);
    }
}
