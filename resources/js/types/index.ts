export type MonitorStatus = 'pending' | 'up' | 'down' | 'paused' | 'maintenance';
export type MonitorType =
    | 'http'
    | 'graphql'
    | 'ping'
    | 'tcp'
    | 'dns'
    | 'tls'
    | 'heartbeat'
    | 'udp'
    | 'websocket'
    | 'mysql'
    | 'redis'
    | 'postgres';

export type Choice = { value: string; label: string };

export type SharedUser = {
    id: number;
    name: string;
    email: string;
};

export type ReverbConfig = { key: string; host: string; port: number; scheme: string };

export type SharedProps = {
    name: string;
    auth: {
        user: SharedUser | null;
        interfaceAuth: 'none' | 'login' | 'cloudflare';
    };
    nominal: {
        apiManaged: boolean;
        probeRegion: string;
        reverb: ReverbConfig | null;
    };
};

export type Toast = { kind: 'success' | 'error'; message: string };

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: SharedProps;
        flashDataType: { toast?: Toast; token?: string };
    }
}

export type Paginated<T> = {
    data: T[];
    current_page: number;
    from: number | null;
    to: number | null;
    total?: number;
    prev_page_url: string | null;
    next_page_url: string | null;
};

export type Point = {
    success: boolean;
    latency_ms: number | null;
    checked_at: string;
};

export type RecentCheck = Point & { message?: string; probe?: string };

export type Uptime = {
    one_hour: number | null;
    twenty_four_hours: number | null;
    seven_days: number | null;
    thirty_days: number | null;
    ninety_days: number | null;
};

export type MonitorCard = {
    id: string;
    name: string;
    description: string | null;
    tags: string[];
    type: MonitorType;
    type_label: string;
    target: string;
    status: MonitorStatus;
    paused: boolean;
    enabled: boolean;
    interval_seconds: number;
    last_checked_at: string | null;
    consecutive_failures: number;
    consecutive_successes: number;
    recent: RecentCheck[];
    uptime: Uptime;
};

export type MonitorStats = Record<MonitorStatus, number>;

export type CheckRow = {
    id: string;
    monitor_id: string;
    monitor_name: string;
    monitor_deleted: boolean;
    probe: string | null;
    success: boolean;
    latency_ms: number | null;
    http_status: number | null;
    resolved_ip: string | null;
    message: string | null;
    checked_at: string;
    conditions: { expression: string; passed: boolean; actual: unknown }[];
};

export type IncidentRow = {
    id: string;
    title: string;
    status: string;
    status_label: string;
    status_color: string;
    impact_label: string;
    impact_color: string;
    status_page_name: string;
    started_at: string;
    resolved_at: string | null;
};

export type ListFilters = { q: string | null; sort: string | null; dir: string | null };

/** How a list is sorted, and where changing it goes. */
export type Sorting = {
    path: string;
    filters: Record<string, string | null>;
    fallback: [column: string, direction: 'asc' | 'desc'];
};
