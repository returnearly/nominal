<?php

declare(strict_types=1);

namespace App\Filament\Resources\StatusPages\RelationManagers;

use App\Filament\Resources\Incidents\IncidentResource;
use Filament\Actions\CreateAction;
use Filament\Actions\DeleteAction;
use Filament\Actions\EditAction;
use Filament\Resources\RelationManagers\RelationManager;
use Filament\Schemas\Schema;
use Filament\Tables\Columns\TextColumn;
use Filament\Tables\Table;

final class IncidentsRelationManager extends RelationManager
{
    protected static string $relationship = 'incidents';

    public function form(Schema $schema): Schema
    {
        return IncidentResource::configureForm($schema, includeStatusPage: false);
    }

    public function table(Table $table): Table
    {
        return $table
            ->recordTitleAttribute('title')
            ->defaultSort('started_at', 'desc')
            ->columns([
                TextColumn::make('title')->searchable(),
                TextColumn::make('status')->badge(),
                TextColumn::make('impact')->badge(),
                TextColumn::make('started_at')->since(),
            ])
            ->headerActions([
                CreateAction::make(),
            ])
            ->recordActions([
                EditAction::make(),
                DeleteAction::make(),
            ]);
    }
}
