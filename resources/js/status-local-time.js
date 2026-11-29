// Status pages are rendered in the application timezone. Show those instants in the viewer's timezone.
(function () {
    const dayOptions = {
        weekday: 'short',
        month: 'short',
        day: 'numeric',
        year: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
        hour12: true,
    };

    const dateTimeOptions = {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hourCycle: 'h23',
    };

    function parts(date, options, timeZone) {
        const config = {
            ...options,
            timeZoneName: 'short',
        };

        if (timeZone) {
            config.timeZone = timeZone;
        }

        const mapped = {};

        for (const part of new Intl.DateTimeFormat('en-US', config).formatToParts(date)) {
            if (part.type !== 'literal') {
                mapped[part.type] = part.value;
            }
        }

        return mapped;
    }

    function pad(value) {
        return String(value).padStart(2, '0');
    }

    function formatStatusTime(date, format, timeZone) {
        const kind = format === 'datetime' ? 'datetime' : 'day';
        const part = parts(date, kind === 'datetime' ? dateTimeOptions : dayOptions, timeZone);
        const zone = part.timeZoneName ? ` ${part.timeZoneName}` : '';

        if (kind === 'datetime') {
            return `${part.year}-${pad(part.month)}-${pad(part.day)} ${pad(part.hour)}:${pad(part.minute)}:${pad(part.second)}${zone}`;
        }

        return `${part.weekday}, ${part.month} ${part.day}, ${part.year} ${part.hour}:${part.minute} ${part.dayPeriod}${zone}`;
    }

    function localizeStatusTimes(root, timeZone) {
        root.querySelectorAll('[data-local-time]').forEach((node) => {
            const value = node.getAttribute('datetime');

            if (! value) {
                return;
            }

            const instant = new Date(value);

            if (Number.isNaN(instant.getTime())) {
                return;
            }

            try {
                node.textContent = formatStatusTime(instant, node.getAttribute('data-local-time'), timeZone);
            } catch {
                // Keep the server-rendered application time.
            }
        });
    }

    if (typeof document !== 'undefined') {
        localizeStatusTimes(document);
    }

    const globalObject = typeof globalThis !== 'undefined' ? globalThis : this;

    if (globalObject.__STATUS_TIME_TEST__) {
        globalObject.formatStatusTime = formatStatusTime;
        globalObject.localizeStatusTimes = localizeStatusTimes;
    }
})();
