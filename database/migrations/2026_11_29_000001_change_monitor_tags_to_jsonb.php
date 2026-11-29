<?php

declare(strict_types=1);

use Illuminate\Database\Migrations\Migration;
use Illuminate\Support\Facades\DB;

return new class extends Migration
{
    public function up(): void
    {
        if (DB::getDriverName() !== 'pgsql') {
            return;
        }

        // json has no equality operator, so Filament's
        // `select distinct monitors.*` cannot load the incident form.
        DB::statement('ALTER TABLE monitors ALTER COLUMN tags TYPE jsonb USING tags::jsonb');
    }

    public function down(): void
    {
        if (DB::getDriverName() !== 'pgsql') {
            return;
        }

        DB::statement('ALTER TABLE monitors ALTER COLUMN tags TYPE json USING tags::json');
    }
};
