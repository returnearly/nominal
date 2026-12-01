<?php

declare(strict_types=1);

namespace App\Filament\Resources\Monitors;

use App\Actions\DefaultConditionExpressions;
use App\Actions\DefaultConditionFormState;
use App\Actions\FillConditionForm;
use App\Actions\LookupDomainExpiration;
use App\Actions\NewConditionExpression;
use App\Actions\ParseConditionExpression;
use App\Actions\RecordConditionExpression;
use App\Enums\ConditionComparator;
use App\Enums\ConditionPlaceholder;
use App\Enums\DnsQueryType;
use App\Enums\HttpMethod;
use App\Enums\IpFamily;
use App\Enums\MonitorStatus;
use App\Enums\MonitorType;
use App\Filament\Resources\Monitors\Pages\CreateMonitor;
use App\Filament\Resources\Monitors\Pages\EditMonitor;
use App\Filament\Resources\Monitors\Pages\ListMonitors;
use App\Filament\Resources\Monitors\Pages\ViewMonitor;
use App\Filament\Resources\Monitors\RelationManagers\CheckResultsRelationManager;
use App\Filament\Support\ApiManagedUi;
use App\Filament\Tables\Columns\MonitorCardColumn;
use App\Models\Monitor;
use App\Models\Probe;
use App\Support\ApiManaged;
use App\Support\MonitorTags;
use App\Support\ProxyUrl;
use BackedEnum;
use Filament\Actions\Action;
use Filament\Forms\Components\KeyValue;
use Filament\Forms\Components\Repeater;
use Filament\Forms\Components\Repeater\TableColumn;
use Filament\Forms\Components\Select;
use Filament\Forms\Components\TagsInput;
use Filament\Forms\Components\Textarea;
use Filament\Forms\Components\TextInput;
use Filament\Forms\Components\Toggle;
use Filament\Resources\Resource;
use Filament\Schemas\Components\Group;
use Filament\Schemas\Components\Section;
use Filament\Schemas\Components\Utilities\Get;
use Filament\Schemas\Components\Utilities\Set;
use Filament\Schemas\Schema;
use Filament\Support\Icons\Heroicon;
use Filament\Tables\Columns\Layout\Stack;
use Filament\Tables\Filters\SelectFilter;
use Filament\Tables\Table;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\SoftDeletingScope;
use Illuminate\Support\Facades\DB;
use InvalidArgumentException;

final class MonitorResource extends Resource
{
    protected static ?string $model = Monitor::class;

    protected static string|BackedEnum|null $navigationIcon = Heroicon::OutlinedSignal;

    protected static ?string $recordTitleAttribute = 'name';

    protected static ?int $navigationSort = 1;

    public static function form(Schema $schema): Schema
    {
        $usesHttp = self::usesHttpRequest(...);
        $usesRequestBody = self::usesRequestBody(...);
        $usesRequestHeaders = self::usesRequestHeaders(...);
        $usesVerifyTls = self::usesVerifyTls(...);
        $usesProxy = self::usesProxy(...);

        return $schema
            ->disabled(ApiManaged::enabled(...))
            ->components([
                Section::make('Monitor')
                    ->columns(2)
                    ->components([
                        TextInput::make('name')->required()->maxLength(255)->columnSpanFull(),
                        TagsInput::make('tags')
                            ->suggestions(self::tagSuggestions(...))
                            ->nestedRecursiveRules(['max:'.MonitorTags::MaxLength])
                            ->columnSpanFull()
                            ->helperText('Filter labels. A monitor can have several.'),
                        Textarea::make('description')
                            ->rows(3)
                            ->columnSpanFull()
                            ->maxLength(4000)
                            ->helperText('What this is, who owns it, and what to do when it fails.'),
                        Select::make('type')
                            ->options(MonitorType::class)
                            ->default(MonitorType::Http)
                            ->required()
                            ->live()
                            ->afterStateUpdated(function (Set $set, mixed $state): void {
                                $set('conditions', DefaultConditionFormState::make()->handle($state));

                                $type = $state instanceof MonitorType
                                    ? $state
                                    : MonitorType::tryFrom((string) $state);

                                if ($type === null) {
                                    return;
                                }

                                if (! $type->usesOutboundProbe()) {
                                    $set('probes', []);
                                    $set('ip_family', IpFamily::Any);
                                }

                                if ($type->wrapsGraphQLBody()) {
                                    $set('method', HttpMethod::Post);
                                } elseif (! $type->usesHttpRequest()) {
                                    $set('method', null);
                                    $set('follow_redirects', true);
                                }

                                if (! $type->usesRequestHeaders()) {
                                    $set('request_headers', []);
                                }

                                if (! $type->usesRequestBody()) {
                                    $set('request_body', null);
                                }

                                if (! $type->usesVerifyTls()) {
                                    $set('verify_tls', true);
                                }

                                if (! $type->usesProxy()) {
                                    $set('proxy_url', null);
                                }

                                if (! $type->usesDnsQuery()) {
                                    $set('dns_query_name', null);
                                    $set('dns_query_type', null);
                                }
                            }),
                        TextInput::make('target')
                            ->required(fn (Get $get): bool => self::type($get)?->isHeartbeat() !== true)
                            ->maxLength(2048)
                            ->placeholder(fn (Get $get): string => match (self::type($get)) {
                                MonitorType::Tcp => 'tcp://db.example.com:5432',
                                MonitorType::Udp => 'udp://dns.example.com:53',
                                MonitorType::Tls => 'tls://db.example.com:5432',
                                MonitorType::Dns => '1.1.1.1',
                                MonitorType::Ping => 'example.com',
                                MonitorType::Heartbeat => 'backup-job',
                                MonitorType::WebSocket => 'wss://example.com/socket',
                                MonitorType::GraphQL => 'https://countries.trevorblades.com/',
                                MonitorType::Mysql => 'mysql://user:pass@db.example.com:3306/app',
                                MonitorType::Redis => 'redis://:pass@cache.example.com:6379/0',
                                MonitorType::Postgres => 'postgres://user:pass@db.example.com:5432/app',
                                default => 'https://example.com/health',
                            })
                            ->helperText(fn (Get $get): ?string => self::type($get)?->usesDatabaseUrl() === true
                                ? 'Connection URL. The probe logs in and runs a version/status query, or your optional command.'
                                : null),
                        Toggle::make('heartbeat_slug_enabled')
                            ->label('Accept slug URL')
                            ->default(false)
                            ->live()
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true)
                            ->afterStateUpdated(function (Set $set, Get $get, mixed $record): void {
                                self::syncHeartbeatUrls($set, $get, $record);
                            })
                            ->helperText('Off by default. When on, /api/heartbeat/{slug} also accepts pings. Anyone who can guess the slug can signal this monitor. The secret token URL keeps working.'),
                        TextInput::make('heartbeat_slug')
                            ->label('Slug')
                            ->maxLength(64)
                            ->live(onBlur: true)
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true && (bool) $get('heartbeat_slug_enabled'))
                            ->required(fn (Get $get): bool => (bool) $get('heartbeat_slug_enabled'))
                            ->dehydrateStateUsing(fn (mixed $state): ?string => Monitor::normalizeHeartbeatSlug($state))
                            ->afterStateUpdated(function (Set $set, Get $get, mixed $record): void {
                                self::syncHeartbeatUrls($set, $get, $record);
                            })
                            ->rule(function (Get $get, mixed $record): \Closure {
                                return function (string $attribute, mixed $value, \Closure $fail) use ($get, $record): void {
                                    if (! $get('heartbeat_slug_enabled')) {
                                        return;
                                    }

                                    $message = Monitor::heartbeatSlugValidationMessage(
                                        Monitor::normalizeHeartbeatSlug($value),
                                        $record instanceof Monitor ? (string) $record->getKey() : null,
                                    );

                                    if ($message !== null) {
                                        $fail($message);
                                    }
                                };
                            })
                            ->helperText('Letters, numbers, and hyphens. Example: nightly-backup.'),
                        TextInput::make('heartbeat_url')
                            ->label('Heartbeat URL')
                            ->disabled()
                            ->copyable()
                            ->dehydrated(false)
                            ->columnSpanFull()
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true)
                            ->afterStateHydrated(function (TextInput $component, mixed $record): void {
                                if ($record instanceof Monitor) {
                                    $component->state($record->heartbeatUrl());
                                }
                            })
                            ->helperText(fn (Get $get): string => (bool) $get('heartbeat_slug_enabled')
                                ? 'GET or POST this slug URL to signal success. The secret token URL below still works. Append /start, /finish, or /error to measure how long a job runs.'
                                : 'GET or POST this URL to signal success. Append /start, /finish, or /error to measure how long a job runs.'),
                        TextInput::make('heartbeat_start_url')
                            ->label('Start URL')
                            ->disabled()
                            ->copyable()
                            ->dehydrated(false)
                            ->columnSpanFull()
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true)
                            ->afterStateHydrated(function (TextInput $component, mixed $record): void {
                                if ($record instanceof Monitor) {
                                    $component->state($record->heartbeatStartUrl());
                                }
                            }),
                        TextInput::make('heartbeat_finish_url')
                            ->label('Finish URL')
                            ->disabled()
                            ->copyable()
                            ->dehydrated(false)
                            ->columnSpanFull()
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true)
                            ->afterStateHydrated(function (TextInput $component, mixed $record): void {
                                if ($record instanceof Monitor) {
                                    $component->state($record->heartbeatFinishUrl());
                                }
                            }),
                        TextInput::make('heartbeat_error_url')
                            ->label('Error URL')
                            ->disabled()
                            ->copyable()
                            ->dehydrated(false)
                            ->columnSpanFull()
                            ->visible(fn (Get $get): bool => self::type($get)?->isHeartbeat() === true)
                            ->afterStateHydrated(function (TextInput $component, mixed $record): void {
                                if ($record instanceof Monitor) {
                                    $component->state($record->heartbeatErrorUrl());
                                }
                            }),
                        TextInput::make('heartbeat_secret_url')
                            ->label('Secret URL')
                            ->disabled()
                            ->copyable()
                            ->dehydrated(false)
                            ->columnSpanFull()
                            ->visible(fn (Get $get, mixed $record): bool => self::type($get)?->isHeartbeat() === true
                                && (bool) $get('heartbeat_slug_enabled')
                                && $record instanceof Monitor
                                && filled($record->heartbeat_token))
                            ->afterStateHydrated(function (TextInput $component, mixed $record): void {
                                if ($record instanceof Monitor) {
                                    $component->state($record->heartbeatTokenUrl());
                                }
                            })
                            ->helperText('This token URL keeps accepting pings when the slug URL is on.'),
                        TextInput::make('dns_query_name')
                            ->label('Query name')
                            ->maxLength(255)
                            ->placeholder('example.com')
                            ->required(fn (Get $get): bool => self::type($get) === MonitorType::Dns)
                            ->visible(self::usesDnsQuery(...)),
                        Select::make('dns_query_type')
                            ->label('Query type')
                            ->options(DnsQueryType::class)
                            ->default(DnsQueryType::A)
                            ->required(fn (Get $get): bool => self::type($get) === MonitorType::Dns)
                            ->visible(self::usesDnsQuery(...)),
                        Select::make('method')
                            ->options(HttpMethod::class)
                            ->default(fn (Get $get): HttpMethod => self::type($get)?->wrapsGraphQLBody() === true
                                ? HttpMethod::Post
                                : HttpMethod::Get)
                            ->visible($usesHttp),
                        Select::make('ip_family')
                            ->options(IpFamily::class)
                            ->default(IpFamily::Any)
                            ->required(self::usesOutboundProbe(...))
                            ->visible(self::usesOutboundProbe(...))
                            ->dehydrated(self::usesOutboundProbe(...)),
                        TextInput::make('interval_seconds')
                            ->numeric()
                            ->required()
                            ->default(60)
                            ->live()
                            ->minValue(fn (Get $get): int => self::formUsesDomainExpiration($get)
                                ? LookupDomainExpiration::MinimumIntervalSeconds
                                : 10)
                            ->rule(function (Get $get): \Closure {
                                return function (string $attribute, mixed $value, \Closure $fail) use ($get): void {
                                    if (! self::formUsesDomainExpiration($get)) {
                                        return;
                                    }

                                    if ((int) $value < LookupDomainExpiration::MinimumIntervalSeconds) {
                                        $fail('The minimum interval for a monitor with a [DOMAIN_EXPIRATION] condition is 300s (5m).');
                                    }
                                };
                            })
                            ->helperText(function (Get $get): ?string {
                                if (self::type($get)?->isHeartbeat() === true) {
                                    return 'How often a heartbeat is expected. After /start, the job must finish within this interval.';
                                }

                                if (self::formUsesDomainExpiration($get)) {
                                    return 'Checks using [DOMAIN_EXPIRATION] must run at least every 5 minutes (300s).';
                                }

                                return null;
                            }),
                        TextInput::make('timeout_seconds')
                            ->numeric()
                            ->default(10)
                            ->minValue(1)
                            ->required(self::usesOutboundProbe(...))
                            ->visible(self::usesOutboundProbe(...))
                            ->dehydrated(self::usesOutboundProbe(...)),
                        TextInput::make('retention_days')->numeric()->required()->default(30)->minValue(1),
                        Toggle::make('enabled')->default(true),
                        Toggle::make('follow_redirects')
                            ->default(true)
                            ->helperText('When off, [REDIRECT] is the Location header. When on, it is the final URL.')
                            ->visible($usesHttp),
                        Toggle::make('verify_tls')
                            ->default(true)
                            ->visible($usesVerifyTls),
                        TextInput::make('proxy_url')
                            ->label('Proxy URL')
                            ->maxLength(2048)
                            ->placeholder('socks5h://127.0.0.1:1080')
                            ->helperText('HTTP (`http://proxy:8080`) or SOCKS (`socks5://`, `socks5h://`). Leave blank to use the environment variables for HTTP checks.')
                            ->dehydrateStateUsing(fn (mixed $state): ?string => filled($state) ? (string) $state : null)
                            ->rule(function (): \Closure {
                                return function (string $attribute, mixed $value, \Closure $fail): void {
                                    if (! filled($value)) {
                                        return;
                                    }

                                    try {
                                        ProxyUrl::parse((string) $value);
                                    } catch (InvalidArgumentException $exception) {
                                        $fail($exception->getMessage());
                                    }
                                };
                            })
                            ->visible($usesProxy)
                            ->columnSpanFull(),
                    ]),
                Section::make('Request')
                    ->visible(fn (Get $get): bool => $usesRequestBody($get) || $usesRequestHeaders($get))
                    ->components([
                        KeyValue::make('request_headers')
                            ->keyLabel('Header')
                            ->valueLabel('Value')
                            ->extraAttributes(['class' => 'nm-secret-header-values'])
                            ->visible($usesRequestHeaders),
                        Textarea::make('request_body')
                            ->rows(6)
                            ->columnSpanFull()
                            ->helperText(fn (Get $get): ?string => match (self::type($get)) {
                                MonitorType::GraphQL => 'Sent as {"query": "..."} with Content-Type application/json.',
                                MonitorType::Http => null,
                                MonitorType::Mysql, MonitorType::Postgres => 'Optional SQL. Defaults to version, plus a table list when a database is set.',
                                MonitorType::Redis => 'Optional Redis command (PING, INFO, DBSIZE). Defaults to PING, INFO server, and DBSIZE.',
                                default => 'Optional payload written after the connection is established.',
                            }),
                    ]),
                Section::make('Conditions')
                    ->description('These are what determine whether an endpoint is healthy or not. Use pat(*text*) to match a substring in [BODY], or pat(https://example.com/*) to assert a [REDIRECT] prefix.')
                    ->visible(self::usesOutboundProbe(...))
                    ->dehydrated(self::usesOutboundProbe(...))
                    ->components([
                        Repeater::make('conditions')
                            ->relationship()
                            ->hiddenLabel()
                            ->table([
                                TableColumn::make('Placeholder')->markAsRequired(),
                                TableColumn::make('Comparator')->markAsRequired()->width('8rem'),
                                TableColumn::make('Value')->markAsRequired(),
                            ])
                            ->schema([
                                Group::make([
                                    Select::make('placeholder')
                                        ->hiddenLabel()
                                        ->options(fn (Get $get): array => ConditionPlaceholder::options(
                                            $get('placeholder'),
                                            self::monitorType($get),
                                        ))
                                        ->default(fn (Get $get): string => NewConditionExpression::make()->handle(self::monitorType($get))['placeholder'])
                                        ->required()
                                        ->native(false)
                                        ->selectablePlaceholder(false)
                                        ->live()
                                        ->afterStateUpdated(function (Set $set, Get $get, mixed $state): void {
                                            self::syncComparator($set, $get, $state);
                                            self::ensureDomainExpirationInterval($set, $get, $state);
                                        }),
                                    TextInput::make('path')
                                        ->hiddenLabel()
                                        ->placeholder('.status')
                                        ->visible(self::isBody(...)),
                                ]),
                                Select::make('comparator')
                                    ->hiddenLabel()
                                    ->options(fn (Get $get): array => ConditionPlaceholder::comparatorOptions(
                                        $get('placeholder'),
                                        $get('comparator'),
                                    ))
                                    ->default(fn (Get $get): string => NewConditionExpression::make()->handle(self::monitorType($get))['comparator'])
                                    ->required()
                                    ->native(false)
                                    ->selectablePlaceholder(false),
                                TextInput::make('value')
                                    ->hiddenLabel()
                                    ->default(fn (Get $get): string => NewConditionExpression::make()->handle(self::monitorType($get))['value'])
                                    ->required(),
                            ])
                            ->mutateRelationshipDataBeforeFillUsing(fn (array $data): array => FillConditionForm::make()->handle($data))
                            ->mutateRelationshipDataBeforeCreateUsing(fn (array $data): array => RecordConditionExpression::make()->handle($data))
                            ->mutateRelationshipDataBeforeSaveUsing(fn (array $data): array => RecordConditionExpression::make()->handle($data))
                            ->orderColumn('sort')
                            ->default(fn (Get $get): array => array_map(
                                ParseConditionExpression::make()->handle(...),
                                DefaultConditionExpressions::make()->handle($get('type')),
                            ))
                            ->minItems(fn (Get $get): int => self::usesOutboundProbe($get) ? 1 : 0)
                            ->dehydrated(self::usesOutboundProbe(...))
                            ->addActionLabel('Add condition')
                            ->live()
                            ->columnSpanFull(),
                    ]),
                Section::make('Routing')
                    ->columns(2)
                    ->components([
                        Select::make('probes')
                            ->relationship('probes', 'name')
                            ->multiple()
                            ->preload()
                            ->default(fn (): array => Probe::defaultIds())
                            ->required(self::usesOutboundProbe(...))
                            ->visible(self::usesOutboundProbe(...))
                            ->dehydrated(self::usesOutboundProbe(...)),
                        Select::make('notificationChannels')
                            ->relationship('notificationChannels', 'name')
                            ->multiple()
                            ->preload(),
                    ]),
            ]);
    }

    public static function table(Table $table): Table
    {
        return $table
            ->poll('10s')
            ->columns([
                Stack::make([
                    MonitorCardColumn::make('name'),
                ]),
            ])
            ->contentGrid([
                'md' => 2,
                'xl' => 4,
            ])
            ->recordUrl(fn (Monitor $record): string => self::getUrl('view', ['record' => $record]))
            ->defaultSort('name')
            ->selectable(false)
            ->paginated([50, 100, 250])
            ->defaultPaginationPageOption(50)
            ->searchable()
            ->searchPlaceholder('Search all monitors')
            ->searchUsing(function (Builder $query, string $search): void {
                $like = '%'.$search.'%';

                $query->where(function (Builder $query) use ($like): void {
                    $query->whereLike('name', $like)
                        ->orWhereLike('target', $like)
                        ->orWhereLike('description', $like)
                        // Tags are jsonb on Postgres, which cannot use LIKE directly.
                        ->orWhereLike(DB::raw('CAST(tags AS TEXT)'), $like);
                });
            })
            ->filters([
                SelectFilter::make('status')
                    ->options(MonitorStatus::class)
                    ->query(function (Builder $query, array $data): Builder {
                        $value = $data['value'] ?? null;

                        if (! filled($value)) {
                            return $query;
                        }

                        if ($value === MonitorStatus::Maintenance->value) {
                            return $query->underMaintenance();
                        }

                        return $query->notUnderMaintenance()->where('status', $value);
                    }),
                SelectFilter::make('type')->options(MonitorType::class),
                SelectFilter::make('tag')
                    ->label('Tag')
                    ->options(self::tagOptions(...))
                    ->query(function (Builder $query, array $data): Builder {
                        $tag = $data['value'] ?? null;

                        if (! is_string($tag) || $tag === '') {
                            return $query;
                        }

                        return $query->tagged($tag);
                    }),
            ])
            ->recordActions([])
            ->toolbarActions([]);
    }

    public static function getRelations(): array
    {
        return [
            CheckResultsRelationManager::class,
        ];
    }

    public static function getPages(): array
    {
        return [
            'index' => ListMonitors::route('/'),
            'create' => CreateMonitor::route('/create'),
            'view' => ViewMonitor::route('/{record}'),
            'edit' => EditMonitor::route('/{record}/edit'),
        ];
    }

    public static function duplicateAction(): Action
    {
        return ApiManagedUi::lock(
            Action::make('duplicate')
                ->label('Duplicate')
                ->icon(Heroicon::OutlinedSquare2Stack)
                ->url(fn (Monitor $record): string => self::getUrl('create', [
                    'replicate' => $record->getRouteKey(),
                ])),
        );
    }

    public static function getRecordRouteBindingEloquentQuery(): Builder
    {
        return parent::getRecordRouteBindingEloquentQuery()
            ->withoutGlobalScopes([
                SoftDeletingScope::class,
            ]);
    }

    private static function usesOutboundProbe(Get $get): bool
    {
        return self::type($get)?->usesOutboundProbe() ?? true;
    }

    private static function usesHttpRequest(Get $get): bool
    {
        return self::type($get)?->usesHttpRequest() ?? false;
    }

    private static function usesRequestBody(Get $get): bool
    {
        return self::type($get)?->usesRequestBody() ?? false;
    }

    private static function usesDnsQuery(Get $get): bool
    {
        return self::type($get)?->usesDnsQuery() ?? false;
    }

    private static function usesVerifyTls(Get $get): bool
    {
        return self::type($get)?->usesVerifyTls() ?? false;
    }

    private static function usesProxy(Get $get): bool
    {
        return self::type($get)?->usesProxy() ?? false;
    }

    private static function usesRequestHeaders(Get $get): bool
    {
        return self::type($get)?->usesRequestHeaders() ?? false;
    }

    private static function type(Get $get): ?MonitorType
    {
        $type = self::monitorType($get);

        if ($type instanceof MonitorType) {
            return $type;
        }

        return MonitorType::tryFrom((string) $type);
    }

    private static function formUsesDomainExpiration(Get $get): bool
    {
        if (self::type($get)?->supportsDomainExpiration() !== true) {
            return false;
        }

        foreach ($get('conditions') ?? [] as $condition) {
            if (! is_array($condition)) {
                continue;
            }

            $placeholder = (string) ($condition['placeholder'] ?? '');
            $expression = (string) ($condition['expression'] ?? '');

            if (
                $placeholder === ConditionPlaceholder::DomainExpiration->value
                || str_contains($expression, ConditionPlaceholder::DomainExpiration->value)
            ) {
                return true;
            }
        }

        return false;
    }

    private static function ensureDomainExpirationInterval(Set $set, Get $get, mixed $state): void
    {
        $placeholder = $state instanceof ConditionPlaceholder
            ? $state->value
            : trim((string) $state);

        if ($placeholder !== ConditionPlaceholder::DomainExpiration->value) {
            return;
        }

        $interval = (int) $get('../../interval_seconds');

        if ($interval < LookupDomainExpiration::MinimumIntervalSeconds) {
            $set('../../interval_seconds', LookupDomainExpiration::MinimumIntervalSeconds);
        }
    }

    private static function isBody(Get $get): bool
    {
        return $get('placeholder') === ConditionPlaceholder::Body->value;
    }

    private static function syncComparator(Set $set, Get $get, mixed $state): void
    {
        $options = ConditionPlaceholder::comparatorOptions($state);
        $current = $get('comparator');
        $current = $current instanceof BackedEnum ? (string) $current->value : trim((string) $current);

        if ($current === '' || ! array_key_exists($current, $options)) {
            $set('comparator', array_key_first($options) ?: ConditionComparator::Equal->value);
        }

        if (! blank($get('value'))) {
            return;
        }

        $placeholder = $state instanceof ConditionPlaceholder
            ? $state
            : ConditionPlaceholder::tryFrom(trim((string) $state));

        if ($placeholder !== null && $placeholder->defaultValue() !== '') {
            $set('value', $placeholder->defaultValue());
        }
    }

    private static function monitorType(Get $get): mixed
    {
        return $get('type') ?? $get('../../type') ?? $get('../../../type');
    }

    private static function syncHeartbeatUrls(Set $set, Get $get, mixed $record): void
    {
        if (! $record instanceof Monitor || blank($record->heartbeat_token)) {
            return;
        }

        $slug = Monitor::normalizeHeartbeatSlug($get('heartbeat_slug'));
        $enabled = (bool) $get('heartbeat_slug_enabled');
        $useSlug = $enabled
            && $slug !== null
            && Monitor::heartbeatSlugValidationMessage($slug, (string) $record->getKey()) === null;
        $base = url('/api/heartbeat/'.($useSlug ? $slug : $record->heartbeat_token));

        $set('heartbeat_url', $base);
        $set('heartbeat_start_url', $base.'/start');
        $set('heartbeat_finish_url', $base.'/finish');
        $set('heartbeat_error_url', $base.'/error');
        $set('heartbeat_secret_url', $record->heartbeatTokenUrl());
    }

    /**
     * @return array<string, string>
     */
    private static function tagOptions(): array
    {
        return Monitor::query()
            ->pluck('tags')
            ->flatten()
            ->filter(fn (mixed $tag): bool => is_string($tag) && $tag !== '')
            ->unique()
            ->sort()
            ->mapWithKeys(fn (string $tag): array => [$tag => $tag])
            ->all();
    }

    /**
     * @return list<string>
     */
    private static function tagSuggestions(): array
    {
        return array_values(self::tagOptions());
    }
}
