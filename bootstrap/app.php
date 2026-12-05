<?php

use App\Http\Middleware\AuthenticateAnonymousOperator;
use App\Http\Middleware\AuthenticateBroadcastSubscriber;
use App\Http\Middleware\LoginCloudflareInterfaceUser;
use App\Http\Middleware\RestrictStatusPageHost;
use Filament\Facades\Filament;
use Illuminate\Contracts\Auth\Middleware\AuthenticatesRequests;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Route;
use ReturnEarly\CloudflareZeroTrust\Http\Middleware\AuthenticateCloudflareAccess;
use Sentry\Laravel\Integration;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
        then: function (): void {
            Route::middleware('api')
                ->prefix('embed')
                ->group(base_path('routes/embed.php'));
        },
    )
    ->withBroadcasting(
        __DIR__.'/../routes/channels.php',
        ['middleware' => ['web', AuthenticateBroadcastSubscriber::class, 'auth:sanctum']],
    )
    ->withMiddleware(function (Middleware $middleware): void {
        $middleware->trustProxies(at: '*');
        $middleware->append(RestrictStatusPageHost::class);

        $middleware->redirectGuestsTo(function (Request $request): ?string {
            $login = Filament::getLoginUrl();

            if ($login === null || $login === $request->fullUrl() || $login === $request->url()) {
                return null;
            }

            return $login;
        });

        $middleware
            ->prependToPriorityList(AuthenticatesRequests::class, AuthenticateCloudflareAccess::class)
            ->prependToPriorityList(AuthenticatesRequests::class, LoginCloudflareInterfaceUser::class)
            ->prependToPriorityList(AuthenticatesRequests::class, AuthenticateAnonymousOperator::class)
            ->prependToPriorityList(AuthenticatesRequests::class, AuthenticateBroadcastSubscriber::class);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        $exceptions->shouldRenderJsonWhen(
            fn (Request $request) => $request->is('api/*') || $request->is('embed/*') || $request->is('graphql') || $request->expectsJson(),
        );

        if (! empty(config('sentry.dsn'))) {
            Integration::handles($exceptions);
        }
    })->create();
