import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../../resources/js/status-local-time.js', import.meta.url), 'utf8');

function load() {
    const context = { __STATUS_TIME_TEST__: true };
    vm.createContext(context);
    vm.runInContext(source, context);

    return context;
}

test('formats a UTC instant in the viewer timezone', () => {
    const { formatStatusTime } = load();
    const instant = new Date('2026-11-29T14:30:00Z');

    assert.equal(formatStatusTime(instant, 'day', 'America/New_York'), 'Sun, Nov 29, 2026 9:30 AM EST');
    assert.equal(formatStatusTime(instant, 'day', 'UTC'), 'Sun, Nov 29, 2026 2:30 PM UTC');
    assert.equal(formatStatusTime(instant, 'day', 'Asia/Kolkata'), 'Sun, Nov 29, 2026 8:00 PM GMT+5:30');
    assert.equal(formatStatusTime(instant, 'day', 'Pacific/Auckland'), 'Mon, Nov 30, 2026 3:30 AM GMT+13');
});

test('keeps daylight saving time in the local abbreviation', () => {
    const { formatStatusTime } = load();

    assert.equal(
        formatStatusTime(new Date('2026-06-15T16:00:00Z'), 'day', 'America/New_York'),
        'Mon, Jun 15, 2026 12:00 PM EDT',
    );
});

test('formats check timestamps with seconds in the viewer timezone', () => {
    const { formatStatusTime } = load();

    assert.equal(
        formatStatusTime(new Date('2026-11-29T14:30:45Z'), 'datetime', 'America/New_York'),
        '2026-11-29 09:30:45 EST',
    );
    assert.equal(
        formatStatusTime(new Date('2026-11-29T05:00:00Z'), 'datetime', 'America/New_York'),
        '2026-11-29 00:00:00 EST',
    );
});

test('rewrites status page times from their machine-readable instant', () => {
    const { localizeStatusTimes } = load();
    const banner = {
        textContent: 'Sun, Nov 29, 2026 2:30 PM',
        getAttribute(name) {
            if (name === 'datetime') {
                return '2026-11-29T14:30:00+00:00';
            }

            if (name === 'data-local-time') {
                return 'day';
            }

            return null;
        },
    };
    const check = {
        textContent: '2026-11-29 14:30:45',
        getAttribute(name) {
            if (name === 'datetime') {
                return '2026-11-29T14:30:45+00:00';
            }

            if (name === 'data-local-time') {
                return 'datetime';
            }

            return null;
        },
    };
    const invalid = {
        textContent: 'Unknown',
        getAttribute() {
            return null;
        },
    };

    localizeStatusTimes({
        querySelectorAll: () => [banner, check, invalid],
    }, 'America/Los_Angeles');

    assert.equal(banner.textContent, 'Sun, Nov 29, 2026 6:30 AM PST');
    assert.equal(check.textContent, '2026-11-29 06:30:45 PST');
    assert.equal(invalid.textContent, 'Unknown');

    localizeStatusTimes({
        querySelectorAll: () => [banner, check],
    }, 'America/Los_Angeles');

    assert.equal(banner.textContent, 'Sun, Nov 29, 2026 6:30 AM PST');
    assert.equal(check.textContent, '2026-11-29 06:30:45 PST');
});
