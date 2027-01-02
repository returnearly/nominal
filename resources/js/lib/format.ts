export function uptime(value: number | null): string {
    if (value == null) {
        return '—';
    }
    return `${value.toFixed(3)}%`;
}

/** How long a monitor with this uptime was offline over a window of `hours`. */
export function offline(value: number, hours: number): string {
    const total = Math.max(0, Math.round(((100 - value) / 100) * hours * 3600));
    if (total < 60) {
        return `${total}s`;
    }
    const days = Math.floor(total / 86400);
    const wholeHours = Math.floor((total % 86400) / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    return (
        (days ? `${days}d` : '') +
        (wholeHours ? `${wholeHours}h` : '') +
        (minutes ? `${minutes}m` : '') +
        (seconds && !days && !wholeHours ? `${seconds}s` : '')
    );
}

export function latency(ms: number | null | undefined): string {
    if (ms == null) {
        return '—';
    }
    return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(2)} s`;
}

const dateTimeFormat = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
const preciseFormat = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'medium' });
const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' });
const relativeFormat = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto', style: 'short' });

export function dateTime(value: string | null, precise = false): string {
    return value ? (precise ? preciseFormat : dateTimeFormat).format(new Date(value)) : '—';
}

export function date(value: string): string {
    return dateFormat.format(new Date(value));
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
    ['day', 86400],
    ['hour', 3600],
    ['minute', 60],
    ['second', 1],
];

export function ago(value: string | null, fallback = 'Never'): string {
    if (!value) {
        return fallback;
    }
    const seconds = (new Date(value).getTime() - Date.now()) / 1000;
    const [unit, size] = UNITS.find(([, size]) => Math.abs(seconds) >= size) ?? ['second', 1];
    return relativeFormat.format(Math.round(seconds / size), unit);
}

export function duration(seconds: number): string {
    if (seconds % 86400 === 0) {
        return `${seconds / 86400}d`;
    }
    if (seconds % 3600 === 0) {
        return `${seconds / 3600}h`;
    }
    if (seconds % 60 === 0) {
        return `${seconds / 60}m`;
    }
    return `${seconds}s`;
}

export function plural(count: number, noun: string): string {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

export function slugify(value: string): string {
    return value
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 64);
}
