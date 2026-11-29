<?php

declare(strict_types=1);

namespace App\Filament\Resources\Incidents;

use App\Enums\IncidentImpact;
use App\Enums\IncidentStatus;
use App\Filament\Resources\Incidents\Pages\CreateIncident;
use App\Filament\Resources\Incidents\Pages\EditIncident;
use App\Filament\Resources\Incidents\Pages\ListIncidents;
use App\Models\Incident;
use App\Models\StatusPage;
use App\Models\StatusPageMonitor;
use BackedEnum;
use Filament\Actions\BulkActionGroup;
use Filament\Actions\DeleteAction;
use Filament\Actions\DeleteBulkAction;
use Filament\Actions\EditAction;
use Filament\Forms\Components\DateTimePicker;
use Filament\Forms\Components\Repeater;
use Filament\Forms\Components\Select;
use Filament\Forms\Components\Textarea;
use Filament\Forms\Components\TextInput;
use Filament\Resources\RelationManagers\RelationManager;
use Filament\Resources\Resource;
use Filament\Schemas\Components\Utilities\Get;
use Filament\Schemas\Schema;
use Filament\Support\Icons\Heroicon;
use Filament\Tables\Columns\TextColumn;
use Filament\Tables\Filters\SelectFilter;
use Filament\Tables\Table;
use Illuminate\Database\Eloquent\Builder;

final class IncidentResource extends Resource
{
    protected static ?string $model = Incident::class;

    protected static string|BackedEnum|null $navigationIcon = Heroicon::OutlinedExclamationTriangle;

    protected static ?string $recordTitleAttribute = 'title';

    protected static ?int $navigationSort = 4;

    public static function form(Schema $schema): Schema
    {
        return self::configureForm($schema);
    }

    public static function configureForm(Schema $schema, bool $includeStatusPage = true): Schema
    {
        $components = [];

        if ($includeStatusPage) {
            $components[] = Select::make('status_page_id')
                ->label('Status page')
                ->options(fn (): array => StatusPage::query()->orderBy('name')->pluck('name', 'id')->all())
                ->searchable()
                ->preload()
                ->required()
                ->live()
                ->rules(['exists:status_pages,id'])
                ->columnSpanFull();
        }

        return $schema
            ->columns(2)
            ->components([
                ...$components,
                TextInput::make('title')->required()->maxLength(255)->columnSpanFull(),
                Select::make('status')
                    ->options(IncidentStatus::class)
                    ->default(IncidentStatus::Investigating)
                    ->required(),
                Select::make('impact')
                    ->options(IncidentImpact::class)
                    ->default(IncidentImpact::Minor)
                    ->required(),
                DateTimePicker::make('started_at')
                    ->default(now())
                    ->required(),
                DateTimePicker::make('resolved_at'),
                Select::make('monitors')
                    ->label('Affected monitors')
                    ->relationship(
                        name: 'monitors',
                        titleAttribute: 'name',
                        modifyQueryUsing: function (Builder $query, Get $get, Select $component): Builder {
                            $pageId = self::statusPageId($get, $component);

                            if ($pageId === null) {
                                return $query->whereKey([]);
                            }

                            return $query->whereIn(
                                $query->getModel()->getQualifiedKeyName(),
                                StatusPageMonitor::query()
                                    ->where('status_page_id', $pageId)
                                    ->select('monitor_id'),
                            );
                        },
                    )
                    ->multiple()
                    ->preload()
                    ->helperText('Only monitors listed on the status page.')
                    ->columnSpanFull(),
                Repeater::make('updates')
                    ->relationship()
                    ->schema([
                        Select::make('status')
                            ->options(IncidentStatus::class)
                            ->required()
                            ->default(IncidentStatus::Investigating),
                        DateTimePicker::make('posted_at')->default(now())->required(),
                        Textarea::make('message')->required()->rows(3)->columnSpanFull(),
                    ])
                    ->columns(2)
                    ->defaultItems(1)
                    ->addActionLabel('Add update')
                    ->columnSpanFull(),
            ]);
    }

    public static function table(Table $table): Table
    {
        return $table
            ->columns([
                TextColumn::make('title')->searchable(),
                TextColumn::make('statusPage.name')->label('Status page')->searchable(),
                TextColumn::make('status')->badge(),
                TextColumn::make('impact')->badge(),
                TextColumn::make('started_at')->since()->sortable(),
            ])
            ->defaultSort('started_at', 'desc')
            ->filters([
                SelectFilter::make('status')->options(IncidentStatus::class),
                SelectFilter::make('status_page_id')
                    ->label('Status page')
                    ->relationship('statusPage', 'name')
                    ->searchable()
                    ->preload(),
            ])
            ->recordActions([
                EditAction::make(),
                DeleteAction::make(),
            ])
            ->toolbarActions([
                BulkActionGroup::make([
                    DeleteBulkAction::make(),
                ]),
            ]);
    }

    public static function getEloquentQuery(): Builder
    {
        return parent::getEloquentQuery()->with('statusPage');
    }

    public static function getPages(): array
    {
        return [
            'index' => ListIncidents::route('/'),
            'create' => CreateIncident::route('/create'),
            'edit' => EditIncident::route('/{record}/edit'),
        ];
    }

    private static function statusPageId(Get $get, Select $component): ?string
    {
        $fromForm = $get('status_page_id');

        if (is_string($fromForm) && $fromForm !== '') {
            return $fromForm;
        }

        $livewire = $component->getLivewire();

        if ($livewire instanceof RelationManager) {
            $key = $livewire->getOwnerRecord()->getKey();

            return is_string($key) ? $key : null;
        }

        $record = $component->getRecord();

        if ($record instanceof Incident && is_string($record->status_page_id)) {
            return $record->status_page_id;
        }

        return null;
    }
}
