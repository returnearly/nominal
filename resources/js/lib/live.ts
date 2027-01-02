import type { LiveEventHandler, LiveTransport } from '@inertiajs/core';
import { echo as echoTransport } from '@inertiajs/react/echo';
import { configureEcho } from '@laravel/echo-react';

import type { ReverbConfig } from '@/types';

const POLL_MS = 10_000;
const CATCH_UP_MS = 2_000;

/** Refreshes live props over Reverb, and polls while Reverb is absent or unreachable. */
export function liveTransport(reverb: () => ReverbConfig | null): LiveTransport {
    const transport = echoTransport().transport as LiveTransport;
    const handlers = new Set<LiveEventHandler>();
    let configured = false;
    let connected = false;
    let timer: ReturnType<typeof setInterval> | undefined;

    const poll = () => {
        if (!connected) {
            handlers.forEach((handler) => handler({}));
        }
    };

    return {
        subscribe(channel, event, handler) {
            const config = reverb();
            if (config && !configured) {
                configureEcho({
                    broadcaster: 'reverb',
                    key: config.key,
                    wsHost: config.host,
                    wsPort: config.port,
                    wssPort: config.port,
                    forceTLS: config.scheme === 'https',
                    enabledTransports: ['ws', 'wss'],
                    namespace: false,
                });
                configured = true;
            }

            handlers.add(handler);
            timer ??= setInterval(poll, POLL_MS);
            const unsubscribe = configured ? transport.subscribe(channel, event, handler) : undefined;
            // Catches events broadcast between rendering the page and subscribing.
            const catchUp = configured ? setTimeout(() => handler({}), CATCH_UP_MS) : undefined;

            return () => {
                clearTimeout(catchUp);
                unsubscribe?.();
                handlers.delete(handler);
                if (handlers.size === 0) {
                    clearInterval(timer);
                    timer = undefined;
                }
            };
        },
        socketId: () => transport.socketId?.() ?? null,
        onStatusChange(callback) {
            return (
                transport.onStatusChange?.((status) => {
                    connected = status;
                    callback(status);
                }) ?? (() => {})
            );
        },
    };
}
