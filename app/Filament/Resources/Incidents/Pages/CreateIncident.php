<?php

declare(strict_types=1);

namespace App\Filament\Resources\Incidents\Pages;

use App\Filament\Resources\Incidents\IncidentResource;
use Filament\Resources\Pages\CreateRecord;

final class CreateIncident extends CreateRecord
{
    protected static string $resource = IncidentResource::class;
}
