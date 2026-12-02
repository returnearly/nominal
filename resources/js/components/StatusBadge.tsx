import type { MonitorStatus } from '../types';

const LABELS: Record<MonitorStatus, string> = {
    up: 'Up',
    down: 'Down',
    pending: 'Pending',
    paused: 'Paused',
    maintenance: 'Maintenance',
};

export default function StatusBadge({ status }: { status: MonitorStatus }) {
    return (
        <span className={`inline-flex items-center gap-1.5 text-sm font-medium status-${status}`}>
            <span
                className={`h-2 w-2 rounded-full ${
                    status === 'up'
                        ? 'bg-nm-celadon'
                        : status === 'down'
                          ? 'bg-nm-down'
                          : 'bg-nm-mist'
                }`}
            />
            {LABELS[status]}
        </span>
    );
}
