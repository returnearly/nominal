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

export type SharedUser = {
    id: string | number;
    name: string;
    email: string;
};

export type SharedProps = {
    name: string;
    status?: string | null;
    auth: {
        user: SharedUser | null;
        interfaceAuth: 'none' | 'login' | 'cloudflare';
    };
    nominal: {
        apiManaged: boolean;
        probeRegion: string;
    };
    flash?: {
        toast?: unknown;
    };
};

export type MonitorCard = {
    id: string;
    name: string;
    description: string | null;
    tags: string[];
    type: MonitorType;
    target: string;
    status: MonitorStatus;
    enabled: boolean;
    interval_seconds: number;
    last_checked_at: string | null;
    consecutive_failures: number;
    consecutive_successes: number;
    recent: Array<{
        success: boolean;
        latency_ms: number | null;
        checked_at: string;
    }>;
    uptime: {
        one_hour: number | null;
        twenty_four_hours: number | null;
        seven_days: number | null;
        thirty_days: number | null;
        ninety_days: number | null;
    };
};

export type MonitorStats = {
    up: number;
    down: number;
    maintenance: number;
    pending: number;
    paused: number;
};

export type CheckResultRow = {
    id: string;
    monitor_id: string;
    monitor_name: string;
    success: boolean;
    latency_ms: number | null;
    http_status: number | null;
    resolved_ip: string | null;
    message: string | null;
    checked_at: string;
};

export type NotificationChannelRow = {
    id: string;
    name: string;
    type: string;
    destination: string | null;
    minimum_open_seconds: number;
    updated_at: string;
};

export type ProbeRow = {
    id: string;
    slug: string;
    name: string;
    queue: string;
    enabled: boolean;
    is_default: boolean;
};

export type StatusPageRow = {
    id: string;
    name: string;
    slug: string;
    published: boolean;
    custom_domain: string | null;
    monitor_count: number;
    updated_at: string;
};

export type IncidentRow = {
    id: string;
    title: string;
    status: string;
    impact: string;
    status_page_name: string;
    started_at: string;
    resolved_at: string | null;
};

export type MaintenanceRow = {
    id: string;
    title: string;
    starts_at: string;
    ends_at: string;
    applies_to_all: boolean;
    cancelled_at: string | null;
    phase: 'active' | 'scheduled' | 'ended' | 'cancelled';
    monitor_count: number;
};

export type ScheduledReportRow = {
    id: string;
    name: string;
    cadence: string;
    scope: string;
    enabled: boolean;
    next_run_at: string | null;
    last_sent_at: string | null;
    last_error: string | null;
};

export type ApiTokenRow = {
    id: string;
    name: string;
    last_used_at: string | null;
    created_at: string;
    expires_at: string | null;
};

export type UserRow = {
    id: number | string;
    name: string;
    email: string;
    created_at: string;
};
