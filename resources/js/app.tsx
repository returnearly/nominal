import '../css/app.css';

import { createInertiaApp, router } from '@inertiajs/react';

import { liveTransport } from './lib/live';
import type { ReverbConfig } from './types';

let reverb: ReverbConfig | null = null;

void createInertiaApp({
    serverHead: true,
    title: (title) => (title ? `${title} · Nominal` : 'Nominal'),
    progress: {
        color: '#5ADEB7',
    },
    live: liveTransport(() => reverb),
    withApp(app, { page }) {
        reverb = page.props.nominal?.reverb ?? null;
        return app;
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
