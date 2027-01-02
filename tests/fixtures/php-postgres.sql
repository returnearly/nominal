CREATE TABLE public.cache (
    key character varying(255) NOT NULL,
    value text NOT NULL,
    expiration bigint NOT NULL
);
CREATE TABLE public.cache_locks (
    key character varying(255) NOT NULL,
    owner character varying(255) NOT NULL,
    expiration bigint NOT NULL
);
CREATE TABLE public.check_aggregates (
    id uuid NOT NULL,
    monitor_id uuid NOT NULL,
    probe_id uuid,
    period_start timestamp(0) without time zone NOT NULL,
    granularity character varying(255) NOT NULL,
    up_count integer DEFAULT 0 NOT NULL,
    down_count integer DEFAULT 0 NOT NULL,
    avg_latency_ms integer
);
CREATE TABLE public.check_results (
    id uuid NOT NULL,
    monitor_id uuid NOT NULL,
    probe_id uuid,
    checked_at timestamp(0) without time zone NOT NULL,
    success boolean NOT NULL,
    latency_ms integer,
    http_status smallint,
    resolved_ip character varying(255),
    certificate_expires_at timestamp(0) without time zone,
    message text,
    condition_results json,
    domain_expires_at timestamp(0) without time zone
);
CREATE TABLE public.failed_jobs (
    id bigint NOT NULL,
    uuid character varying(255) NOT NULL,
    connection character varying(255) NOT NULL,
    queue character varying(255) NOT NULL,
    payload text NOT NULL,
    exception text NOT NULL,
    failed_at timestamp(0) without time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
);
CREATE SEQUENCE public.failed_jobs_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE public.failed_jobs_id_seq OWNED BY public.failed_jobs.id;
CREATE TABLE public.incident_monitor (
    incident_id uuid NOT NULL,
    monitor_id uuid NOT NULL
);
CREATE TABLE public.incident_updates (
    id uuid NOT NULL,
    incident_id uuid NOT NULL,
    status character varying(255) NOT NULL,
    message text NOT NULL,
    posted_at timestamp(0) without time zone NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.incidents (
    id uuid NOT NULL,
    status_page_id uuid NOT NULL,
    title character varying(255) NOT NULL,
    status character varying(255) NOT NULL,
    impact character varying(255) NOT NULL,
    started_at timestamp(0) without time zone NOT NULL,
    resolved_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.job_batches (
    id character varying(255) NOT NULL,
    name character varying(255) NOT NULL,
    total_jobs integer NOT NULL,
    pending_jobs integer NOT NULL,
    failed_jobs integer NOT NULL,
    failed_job_ids text NOT NULL,
    options text,
    cancelled_at integer,
    created_at integer NOT NULL,
    finished_at integer
);
CREATE TABLE public.jobs (
    id bigint NOT NULL,
    queue character varying(255) NOT NULL,
    payload text NOT NULL,
    attempts smallint NOT NULL,
    reserved_at integer,
    available_at integer NOT NULL,
    created_at integer NOT NULL
);
CREATE SEQUENCE public.jobs_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE public.jobs_id_seq OWNED BY public.jobs.id;
CREATE TABLE public.maintenance_window_monitor (
    maintenance_window_id uuid NOT NULL,
    monitor_id uuid NOT NULL
);
CREATE TABLE public.maintenance_windows (
    id uuid NOT NULL,
    title character varying(255) NOT NULL,
    message text,
    starts_at timestamp(0) without time zone NOT NULL,
    ends_at timestamp(0) without time zone,
    applies_to_all boolean DEFAULT false NOT NULL,
    cancelled_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.migrations (
    id integer NOT NULL,
    migration character varying(255) NOT NULL,
    batch integer NOT NULL
);
CREATE SEQUENCE public.migrations_id_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE public.migrations_id_seq OWNED BY public.migrations.id;
CREATE TABLE public.monitor_conditions (
    id uuid NOT NULL,
    monitor_id uuid NOT NULL,
    expression character varying(255) NOT NULL,
    sort integer DEFAULT 0 NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.monitor_notification_channel (
    monitor_id uuid NOT NULL,
    notification_channel_id uuid NOT NULL,
    failure_threshold integer DEFAULT 3 NOT NULL,
    success_threshold integer DEFAULT 2 NOT NULL,
    send_on_resolved boolean DEFAULT true NOT NULL,
    reminder_interval_seconds integer,
    triggered boolean DEFAULT false NOT NULL,
    last_notified_at timestamp(0) without time zone,
    triggered_at timestamp(0) without time zone
);
CREATE TABLE public.monitor_probe (
    monitor_id uuid NOT NULL,
    probe_id uuid NOT NULL
);
CREATE TABLE public.monitors (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    type character varying(255) NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    interval_seconds integer DEFAULT 60 NOT NULL,
    timeout_seconds integer DEFAULT 10 NOT NULL,
    ip_family character varying(255) DEFAULT 'any'::character varying NOT NULL,
    target character varying(255) NOT NULL,
    method character varying(255),
    request_headers text,
    request_body text,
    follow_redirects boolean DEFAULT true NOT NULL,
    verify_tls boolean DEFAULT true NOT NULL,
    status character varying(255) DEFAULT 'pending'::character varying NOT NULL,
    last_checked_at timestamp(0) without time zone,
    next_check_at timestamp(0) without time zone,
    last_status_changed_at timestamp(0) without time zone,
    consecutive_successes integer DEFAULT 0 NOT NULL,
    consecutive_failures integer DEFAULT 0 NOT NULL,
    retention_days integer DEFAULT 30 NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    deleted_at timestamp(0) without time zone,
    dns_query_name character varying(255),
    dns_query_type character varying(255),
    heartbeat_token character varying(64),
    last_heartbeat_at timestamp(0) without time zone,
    heartbeat_started_at timestamp(0) without time zone,
    proxy_url text,
    description text,
    tags jsonb,
    heartbeat_slug character varying(64),
    heartbeat_slug_enabled boolean DEFAULT false NOT NULL
);
CREATE TABLE public.notification_channels (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    type character varying(255) NOT NULL,
    config text NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    minimum_open_seconds integer DEFAULT 0 NOT NULL
);
CREATE TABLE public.password_reset_tokens (
    email character varying(255) NOT NULL,
    token character varying(255) NOT NULL,
    created_at timestamp(0) without time zone
);
CREATE TABLE public.personal_access_tokens (
    id bigint NOT NULL,
    tokenable_type character varying(255) NOT NULL,
    tokenable_id bigint NOT NULL,
    name text NOT NULL,
    token character varying(64) NOT NULL,
    abilities text,
    last_used_at timestamp(0) without time zone,
    expires_at timestamp(0) without time zone,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE SEQUENCE public.personal_access_tokens_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE public.personal_access_tokens_id_seq OWNED BY public.personal_access_tokens.id;
CREATE TABLE public.probes (
    id uuid NOT NULL,
    slug character varying(255) NOT NULL,
    name character varying(255) NOT NULL,
    queue character varying(255) NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone,
    is_default boolean DEFAULT false NOT NULL
);
CREATE TABLE public.push_subscriptions (
    id uuid NOT NULL,
    notification_channel_id uuid NOT NULL,
    user_id bigint,
    endpoint text NOT NULL,
    endpoint_hash character varying(64) NOT NULL,
    public_key character varying(512) NOT NULL,
    auth_token character varying(255) NOT NULL,
    content_encoding character varying(255) DEFAULT 'aes128gcm'::character varying NOT NULL,
    user_agent character varying(255),
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.scheduled_report_monitor (
    scheduled_report_id uuid NOT NULL,
    monitor_id uuid NOT NULL
);
CREATE TABLE public.scheduled_reports (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    type character varying(255) NOT NULL,
    cadence character varying(255) NOT NULL,
    send_time character varying(255) NOT NULL,
    weekday smallint,
    day_of_month smallint,
    scope character varying(255) NOT NULL,
    tags json,
    recipients json NOT NULL,
    next_run_at timestamp(0) without time zone,
    last_sent_at timestamp(0) without time zone,
    last_error text,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.sessions (
    id character varying(255) NOT NULL,
    user_id bigint,
    ip_address character varying(45),
    user_agent text,
    payload text NOT NULL,
    last_activity integer NOT NULL
);
CREATE TABLE public.status_page_monitor (
    id uuid NOT NULL,
    status_page_id uuid NOT NULL,
    monitor_id uuid NOT NULL,
    public_name character varying(255),
    sort integer DEFAULT 0 NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.status_pages (
    id uuid NOT NULL,
    name character varying(255) NOT NULL,
    slug character varying(255) NOT NULL,
    custom_domain character varying(255),
    headline character varying(255),
    description text,
    logo_url character varying(255),
    favicon_url character varying(255),
    footer_text character varying(255),
    custom_css text,
    theme character varying(255) DEFAULT 'dark'::character varying NOT NULL,
    published boolean DEFAULT false NOT NULL,
    show_targets boolean DEFAULT false NOT NULL,
    password character varying(255),
    refresh_seconds integer DEFAULT 30 NOT NULL,
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE TABLE public.users (
    id bigint NOT NULL,
    name character varying(255) NOT NULL,
    email character varying(255) NOT NULL,
    email_verified_at timestamp(0) without time zone,
    password character varying(255) NOT NULL,
    remember_token character varying(100),
    created_at timestamp(0) without time zone,
    updated_at timestamp(0) without time zone
);
CREATE SEQUENCE public.users_id_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE public.users_id_seq OWNED BY public.users.id;
ALTER TABLE ONLY public.failed_jobs ALTER COLUMN id SET DEFAULT nextval('public.failed_jobs_id_seq'::regclass);
ALTER TABLE ONLY public.jobs ALTER COLUMN id SET DEFAULT nextval('public.jobs_id_seq'::regclass);
ALTER TABLE ONLY public.migrations ALTER COLUMN id SET DEFAULT nextval('public.migrations_id_seq'::regclass);
ALTER TABLE ONLY public.personal_access_tokens ALTER COLUMN id SET DEFAULT nextval('public.personal_access_tokens_id_seq'::regclass);
ALTER TABLE ONLY public.users ALTER COLUMN id SET DEFAULT nextval('public.users_id_seq'::regclass);
INSERT INTO public.cache VALUES ('laravel-cache-nominal:metrics:counter:nominal_results_total:eb399d26b74bbec1ea0473bff6e5e6f0', 'i:1;', 2114231234);
INSERT INTO public.cache VALUES ('laravel-cache-nominal:metrics:counter:nominal_results_total:9639b765d0decdd7f28b17d50e5b451a', 'i:1;', 2114231234);
INSERT INTO public.cache VALUES ('laravel-cache-nominal:metrics:gauge:nominal_monitor_up:b043d1d866269eda1e33faa76611334d', 'i:0;', 2114231234);
INSERT INTO public.cache VALUES ('laravel-cache-nominal:metrics:gauge:nominal_check_latency_ms:b043d1d866269eda1e33faa76611334d', 'i:0;', 2114231234);
INSERT INTO public.cache VALUES ('laravel-cache-nominal:metrics:index', 'a:4:{s:78:"nominal:metrics:counter:nominal_results_total:eb399d26b74bbec1ea0473bff6e5e6f0";a:3:{s:4:"type";s:7:"counter";s:4:"name";s:21:"nominal_results_total";s:6:"labels";a:4:{s:7:"monitor";s:10:"Legacy TCP";s:4:"type";s:3:"tcp";s:7:"success";s:4:"true";s:6:"region";s:5:"local";}}s:73:"nominal:metrics:gauge:nominal_monitor_up:b043d1d866269eda1e33faa76611334d";a:3:{s:4:"type";s:5:"gauge";s:4:"name";s:18:"nominal_monitor_up";s:6:"labels";a:3:{s:7:"monitor";s:10:"Legacy TCP";s:4:"type";s:3:"tcp";s:6:"region";s:5:"local";}}s:79:"nominal:metrics:gauge:nominal_check_latency_ms:b043d1d866269eda1e33faa76611334d";a:3:{s:4:"type";s:5:"gauge";s:4:"name";s:24:"nominal_check_latency_ms";s:6:"labels";a:3:{s:7:"monitor";s:10:"Legacy TCP";s:4:"type";s:3:"tcp";s:6:"region";s:5:"local";}}s:78:"nominal:metrics:counter:nominal_results_total:9639b765d0decdd7f28b17d50e5b451a";a:3:{s:4:"type";s:7:"counter";s:4:"name";s:21:"nominal_results_total";s:6:"labels";a:4:{s:7:"monitor";s:10:"Legacy TCP";s:4:"type";s:3:"tcp";s:7:"success";s:5:"false";s:6:"region";s:5:"local";}}}', 2114231234);
INSERT INTO public.cache VALUES ('laravel-cache-legacy', 's:5:"value";', 1798871834);
INSERT INTO public.check_aggregates VALUES ('01a2d514-b768-7b8d-bab5-071194f71461', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1', '2027-01-02 06:00:00', 'hour', 1, 1, 0);
INSERT INTO public.check_aggregates VALUES ('01a2d514-b76a-7370-a136-4dbaf5baa39f', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', NULL, '2027-01-02 06:00:00', 'hour', 1, 1, 0);
INSERT INTO public.check_aggregates VALUES ('01a2d514-b76b-7737-b6e4-f691adb8bc76', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1', '2027-01-02 00:00:00', 'day', 1, 1, 0);
INSERT INTO public.check_aggregates VALUES ('01a2d514-b76f-7a0c-8fa2-57c4480f8fc7', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', NULL, '2027-01-02 00:00:00', 'day', 1, 1, 0);
INSERT INTO public.check_results VALUES ('01a2d514-b74d-7e1c-a6e7-f4f01e36a631', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1', '2027-01-02 06:27:14', true, 0, NULL, '127.0.0.1', NULL, NULL, '[{"expression":"[CONNECTED] == true","passed":true,"actual":"true"}]', NULL);
INSERT INTO public.check_results VALUES ('01a2d514-b75f-79ca-879a-6c0307c83bb2', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1', '2027-01-02 06:27:14', false, 0, NULL, NULL, NULL, 'Connection refused', '[{"expression":"[CONNECTED] == true","passed":false,"actual":"false"}]', NULL);
INSERT INTO public.failed_jobs VALUES (1, '419db9af-fe6c-44a6-94ff-9cc434960786', 'database', 'default', '{}', 'boom', '2027-01-02 06:27:14');
INSERT INTO public.incident_monitor VALUES ('01a2d514-b778-7e72-97c9-c50dcfcb3986', '01a2d514-b6ee-75b6-b0fc-328edd1f183f');
INSERT INTO public.incident_updates VALUES ('01a2d514-b77b-72c8-8ac7-dccdc89557e6', '01a2d514-b778-7e72-97c9-c50dcfcb3986', 'investigating', 'Looking into it', '2027-01-02 05:57:14', '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.incidents VALUES ('01a2d514-b778-7e72-97c9-c50dcfcb3986', '01a2d514-b772-7093-a955-76113ed7ebcf', 'Legacy Incident', 'investigating', 'minor', '2027-01-02 05:27:14', NULL, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.jobs VALUES (1, 'checks.local', '{"uuid":"0746c707-756d-4c7a-88b3-d44a87bf8718","displayName":"App\\Jobs\\RunCheckJob","job":"Illuminate\\Queue\\CallQueuedHandler@call","maxTries":1,"maxExceptions":null,"failOnTimeout":false,"countCrashesAsExceptions":false,"backoff":null,"timeout":null,"retryUntil":null,"deleteWhenMissingModels":false,"data":{"commandName":"App\\Jobs\\RunCheckJob","command":"O:20:\"App\\Jobs\\RunCheckJob\":3:{s:9:\"monitorId\";s:36:\"01a2d514-b6ee-75b6-b0fc-328edd1f183f\";s:7:\"probeId\";s:36:\"01a2d514-b6e1-70f1-852f-c583c4a9c5f1\";s:5:\"queue\";s:12:\"checks.local\";}","batchId":null},"createdAt":1798871234,"delay":null}', 0, NULL, 1798871234, 1798871234);
INSERT INTO public.jobs VALUES (2, 'checks.local', '{"uuid":"01bf9ab6-93d3-40a5-be34-556d7efb5d68","displayName":"App\\Jobs\\RunCheckJob","job":"Illuminate\\Queue\\CallQueuedHandler@call","maxTries":1,"maxExceptions":null,"failOnTimeout":false,"countCrashesAsExceptions":false,"backoff":null,"timeout":null,"retryUntil":null,"deleteWhenMissingModels":false,"data":{"commandName":"App\\Jobs\\RunCheckJob","command":"O:20:\"App\\Jobs\\RunCheckJob\":3:{s:9:\"monitorId\";s:36:\"01a2d514-b706-7ac8-a300-069998062aaa\";s:7:\"probeId\";s:36:\"01a2d514-b6e1-70f1-852f-c583c4a9c5f1\";s:5:\"queue\";s:12:\"checks.local\";}","batchId":null},"createdAt":1798871234,"delay":null}', 0, NULL, 1798871234, 1798871234);
INSERT INTO public.jobs VALUES (3, 'checks.local', '{"uuid":"f29c1c88-33dc-44a9-8153-034913f44588","displayName":"App\\Jobs\\RunCheckJob","job":"Illuminate\\Queue\\CallQueuedHandler@call","maxTries":1,"maxExceptions":null,"failOnTimeout":false,"countCrashesAsExceptions":false,"backoff":null,"timeout":null,"retryUntil":null,"deleteWhenMissingModels":false,"data":{"commandName":"App\\Jobs\\RunCheckJob","command":"O:20:\"App\\Jobs\\RunCheckJob\":3:{s:9:\"monitorId\";s:36:\"01a2d514-b70f-7e18-a6c2-11555383f039\";s:7:\"probeId\";s:36:\"01a2d514-b6e1-70f1-852f-c583c4a9c5f1\";s:5:\"queue\";s:12:\"checks.local\";}","batchId":null},"createdAt":1798871234,"delay":null}', 0, NULL, 1798871234, 1798871234);
INSERT INTO public.jobs VALUES (4, 'checks.local', '{"uuid":"d2129c86-2234-4a83-babb-12d643d2f6b0","displayName":"App\\Jobs\\RunCheckJob","job":"Illuminate\\Queue\\CallQueuedHandler@call","maxTries":1,"maxExceptions":null,"failOnTimeout":false,"countCrashesAsExceptions":false,"backoff":null,"timeout":null,"retryUntil":null,"deleteWhenMissingModels":false,"data":{"commandName":"App\\Jobs\\RunCheckJob","command":"O:20:\"App\\Jobs\\RunCheckJob\":3:{s:9:\"monitorId\";s:36:\"01a2d514-b71d-702d-a3bf-7cabf0a7e741\";s:7:\"probeId\";s:36:\"01a2d514-b6e1-70f1-852f-c583c4a9c5f1\";s:5:\"queue\";s:12:\"checks.local\";}","batchId":null},"createdAt":1798871234,"delay":null}', 0, NULL, 1798871234, 1798871234);
INSERT INTO public.maintenance_window_monitor VALUES ('01a2d514-b77c-77ae-a757-68206e09b179', '01a2d514-b6ee-75b6-b0fc-328edd1f183f');
INSERT INTO public.maintenance_windows VALUES ('01a2d514-b77c-77ae-a757-68206e09b179', 'Database upgrade', 'Expected downtime during the upgrade.', '2027-01-02 04:27:14', '2027-01-02 05:27:14', false, NULL, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.migrations VALUES (1, '0001_01_01_000000_create_users_table', 1);
INSERT INTO public.migrations VALUES (2, '0001_01_01_000001_create_cache_table', 1);
INSERT INTO public.migrations VALUES (3, '0001_01_01_000002_create_jobs_table', 1);
INSERT INTO public.migrations VALUES (4, '2026_08_18_000001_create_nominal_tables', 1);
INSERT INTO public.migrations VALUES (5, '2026_08_18_211056_create_personal_access_tokens_table', 1);
INSERT INTO public.migrations VALUES (6, '2026_08_19_021500_add_next_check_at_and_uuid_check_keys', 1);
INSERT INTO public.migrations VALUES (7, '2026_08_20_000001_add_dns_query_fields_to_monitors', 1);
INSERT INTO public.migrations VALUES (8, '2026_08_20_000002_add_heartbeat_fields_to_monitors', 1);
INSERT INTO public.migrations VALUES (9, '2026_08_20_000003_make_check_results_probe_id_nullable', 1);
INSERT INTO public.migrations VALUES (10, '2026_08_20_000004_add_heartbeat_started_at_to_monitors', 1);
INSERT INTO public.migrations VALUES (11, '2026_08_20_000004_add_is_default_to_probes', 1);
INSERT INTO public.migrations VALUES (12, '2026_08_20_000005_add_proxy_url_to_monitors', 1);
INSERT INTO public.migrations VALUES (13, '2026_08_20_000005_add_tags_and_description_to_monitors', 1);
INSERT INTO public.migrations VALUES (14, '2026_08_20_000006_drop_group_from_monitors', 1);
INSERT INTO public.migrations VALUES (15, '2026_08_20_000007_create_status_pages_tables', 1);
INSERT INTO public.migrations VALUES (16, '2026_08_20_000008_create_maintenance_windows_tables', 1);
INSERT INTO public.migrations VALUES (17, '2026_08_20_000009_add_domain_expires_at_to_check_results', 1);
INSERT INTO public.migrations VALUES (18, '2026_08_21_000001_add_relation_and_lookup_indexes', 1);
INSERT INTO public.migrations VALUES (19, '2026_08_21_000002_add_heartbeat_slug_to_monitors', 1);
INSERT INTO public.migrations VALUES (20, '2026_10_02_000001_index_recent_check_results', 1);
INSERT INTO public.migrations VALUES (21, '2026_10_08_000001_add_minimum_open_seconds_and_triggered_at', 1);
INSERT INTO public.migrations VALUES (22, '2026_10_08_000001_create_push_subscriptions_table', 1);
INSERT INTO public.migrations VALUES (23, '2026_10_08_120000_create_scheduled_reports_tables', 1);
INSERT INTO public.migrations VALUES (24, '2026_11_17_000001_backfill_heartbeat_slug_enabled', 1);
INSERT INTO public.migrations VALUES (25, '2026_11_29_000001_change_monitor_tags_to_jsonb', 1);
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b6f4-7651-bd9c-f4bebd595256', '01a2d514-b6ee-75b6-b0fc-328edd1f183f', '[STATUS] >= 200', 0, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b6f5-7374-97da-74ab330544b4', '01a2d514-b6ee-75b6-b0fc-328edd1f183f', '[STATUS] <= 299', 1, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b708-7160-85b6-515f19c42e97', '01a2d514-b706-7ac8-a300-069998062aaa', '[STATUS] >= 200', 0, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b709-7e9b-bfc7-4273b79f303b', '01a2d514-b706-7ac8-a300-069998062aaa', '[STATUS] <= 299', 1, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b711-738d-b89f-88859d4de2f3', '01a2d514-b70f-7e18-a6c2-11555383f039', '[DNS_RCODE] == NOERROR', 0, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_conditions VALUES ('01a2d514-b71e-700c-96b7-c63ea3c4a7fc', '01a2d514-b71d-702d-a3bf-7cabf0a7e741', '[CONNECTED] == true', 0, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.monitor_notification_channel VALUES ('01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b72e-790a-b3f7-7fefa0128541', 1, 2, true, NULL, false, NULL, NULL);
INSERT INTO public.monitor_probe VALUES ('01a2d514-b6ee-75b6-b0fc-328edd1f183f', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1');
INSERT INTO public.monitor_probe VALUES ('01a2d514-b706-7ac8-a300-069998062aaa', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1');
INSERT INTO public.monitor_probe VALUES ('01a2d514-b70f-7e18-a6c2-11555383f039', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1');
INSERT INTO public.monitor_probe VALUES ('01a2d514-b71d-702d-a3bf-7cabf0a7e741', '01a2d514-b6e1-70f1-852f-c583c4a9c5f1');
INSERT INTO public.monitors VALUES ('01a2d514-b6ee-75b6-b0fc-328edd1f183f', 'Legacy HTTP', 'http', true, 60, 10, 'any', 'https://example.com', 'GET', 'eyJpdiI6IllTdm93Y1paMVh2cnR6UFlHUE5iN1E9PSIsInZhbHVlIjoiYzJ3bGpKU0t1aVQ2YnVkcjR4aGpHc282VGc1Nk1HMDEyV0l5aHFuaFZJTT0iLCJtYWMiOiJlODAzNjU3MzkxMDBkOWQ2MzkxMzc4YWYyMjE3YWQ3ZDc5ZDc5YjhmOTMxNTljN2FiNGRhOWMwMWM1ZjEyMjdiIiwidGFnIjoiIn0=', NULL, true, true, 'pending', NULL, '2027-01-02 06:28:14', NULL, 0, 0, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, NULL, NULL, NULL, NULL, NULL, 'eyJpdiI6ImtMeGRmVmllVDdTODNFY0NlaDRISWc9PSIsInZhbHVlIjoiZVI3UmFrRTRNYjBXTUNpdDgrNWZsdGxZYURITlJveWRuOE41TkNUSWFBYWtaaVUzaTVaU1o4QUVyZ3dPY0pBciIsIm1hYyI6IjJlYWMxYWJkNzc4OWU1ZmM3NzdlOGU1ZjNmMTFiNGU1NjM3YjRiYzlmOTI1NTdkNGIwNzI3MzY5NTE2MjY1Y2MiLCJ0YWciOiIifQ==', 'From PHP', '["legacy"]', NULL, false);
INSERT INTO public.monitors VALUES ('01a2d514-b706-7ac8-a300-069998062aaa', 'Legacy GraphQL', 'graphql', true, 60, 10, 'any', 'https://example.com/graphql', 'POST', 'eyJpdiI6InJGZngxUzgwY0VCdHNYTkNxTDNDK0E9PSIsInZhbHVlIjoiMy9qSzNFT3paYjhnZXd5SkZNUWpYUT09IiwibWFjIjoiZTgzZmFhYWNmNDc4ZjRhMTVlZjE2YmQ0YjlkNTc5M2M3ZTEyOGM4ZTczNjljNGMyNGI3YjM4OTA2OTQxMzc3OSIsInRhZyI6IiJ9', '{ __typename }', true, true, 'pending', NULL, '2027-01-02 06:28:14', NULL, 0, 0, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, '[]', NULL, false);
INSERT INTO public.monitors VALUES ('01a2d514-b70f-7e18-a6c2-11555383f039', 'Legacy DNS', 'dns', true, 60, 10, 'any', '1.1.1.1', NULL, NULL, NULL, true, true, 'pending', NULL, '2027-01-02 06:28:14', NULL, 0, 0, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, 'example.com', 'MX', NULL, NULL, NULL, NULL, NULL, '[]', NULL, false);
INSERT INTO public.monitors VALUES ('01a2d514-b719-7d91-8154-770218a18670', 'Legacy Heartbeat', 'heartbeat', true, 60, 10, 'any', 'backup', NULL, NULL, NULL, true, true, 'pending', NULL, '2027-01-02 06:28:14', NULL, 0, 0, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, NULL, NULL, 'iAmUp3M3oVWfobxtzAPSdi0FiBgaUThSiT1c9chfQ16FMFHj', NULL, NULL, NULL, NULL, '[]', 'legacy-backup', true);
INSERT INTO public.monitors VALUES ('01a2d514-b72c-7e14-8d6e-c5cdfc76d613', 'Legacy Deleted', 'http', true, 60, 10, 'any', 'https://example.com/health', 'GET', 'eyJpdiI6IkdPbU85QmRiaDkrSk0xMVh4NVNGRWc9PSIsInZhbHVlIjoiQ0tIdmlWNzAwd3d6bmxYMzFRWkIrUT09IiwibWFjIjoiM2YwNzIzMjkwNGRhYTE5YTVkZDlmZTZkN2E2N2U4ZTBmYzRmZmQyYzEwNmNmM2E2NGU1YzY1ZWU0ODY2YzVjYyIsInRhZyI6IiJ9', NULL, true, true, 'pending', NULL, '2027-01-02 06:27:14', NULL, 0, 0, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, NULL, NULL, NULL, NULL, NULL, NULL, '[]', NULL, false);
INSERT INTO public.monitors VALUES ('01a2d514-b71d-702d-a3bf-7cabf0a7e741', 'Legacy TCP', 'tcp', true, 60, 10, 'any', '127.0.0.1:1', NULL, NULL, NULL, true, true, 'down', '2027-01-02 06:27:14', '2027-01-02 06:28:14', '2027-01-02 06:27:14', 0, 1, 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, '[]', NULL, false);
INSERT INTO public.notification_channels VALUES ('01a2d514-b72e-790a-b3f7-7fefa0128541', 'Legacy Hook', 'webhook', 'eyJpdiI6Ikpua3hSdlY1czg0SFUvUGlTMmVhZHc9PSIsInZhbHVlIjoiMTB3ajVTQ0xwRWtuN25EbzFvTDRLL3cxQUJZYUJvZDRDSHhiSkVxM0o4MGF6dUpGV0pKZEV1MCtkZ0tDRXE5diIsIm1hYyI6Ijc0NmNmYzZhMWMyZTM3NGQ3Mjk4YTc1ZDE1NzhhODk4ZmI1ZDhmMzQyMWQ3ZTllNTkxMTJhZDEzYTVhNzNlZmQiLCJ0YWciOiIifQ==', '2027-01-02 06:27:14', '2027-01-02 06:27:14', 0);
INSERT INTO public.notification_channels VALUES ('01a2d514-b733-799d-a591-3be205f27974', 'Legacy Browser', 'web_push', 'eyJpdiI6Imt5QnI0NmhtemVabHNzakh5VUMvRlE9PSIsInZhbHVlIjoiT1lzWjNwN3JLdlYvZnVkQlAxZVkwZllvaHR3Q1NONjk5WUFWVXczWTVxeU1iRFJhaFA2WDZkRDNBLzdXd1VPK1JrWEdHaFErUWROU0IwWUNjYjZXd013R0tzOEhXRVhNdHJ4dHgyWlV1aFlHTEQ3ZUJvVEpVempidjFjY3J4eXZZV0IrbnFnS0djaFZwaGpGcWpVVE1Nd0lSZ2ZFMC92by9GQTFYU0x1VWRUcVBvL1RRdU8za1VuY2J2SjYxaEcyMXlmVHRxY0oycW8rb3ZBcVpOY3krMm95eW41YWtDWktJV2xJcC83b1FGZmNsREtLaGRSbndGQktjdUgyYWp3bGhVVzdkYk9mWGwyem5lMUJpSGl0ekdYQU9pOWVlWThNQTdoY21Kd0RJZjA9IiwibWFjIjoiY2IzNTYxYmYyMzE5ZDQ3YjY1ZDJhZjFhYTk3OGY1OTA0ZTdkNzYwZjkzMTM4OTYwNzYxYmJmNDJkYTIzNGUzYSIsInRhZyI6IiJ9', '2027-01-02 06:27:14', '2027-01-02 06:27:14', 0);
INSERT INTO public.personal_access_tokens VALUES (1, 'App\Models\User', 1, 'legacy', '3ced459a43a9bac79b675c4f0e947107480c5f6a3319083cfd2b9a1f51fda209', '["*"]', NULL, NULL, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.probes VALUES ('01a2d514-b6e1-70f1-852f-c583c4a9c5f1', 'local', 'Local', 'checks.local', true, '2027-01-02 06:27:14', '2027-01-02 06:27:14', true);
INSERT INTO public.push_subscriptions VALUES ('01a2d514-b73c-7cac-a63b-a2e352967cce', '01a2d514-b733-799d-a591-3be205f27974', 1, 'https://push.example.com/s/e061d85e-b06a-3688-ae81-454f3ae82d88', 'ace388f154b80d1f3e24991256c3ecb72ed30b6609c5dee300aaa69111af65b6', 'b9a822b7fde9a99be649fd87300377dca89aeddcc00e26802e2f3e799917cefc', 'ee82f296ef45ef58dc27721a480ceb93d94d361c', 'aes128gcm', 'Mozilla/5.0', '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.scheduled_report_monitor VALUES ('01a2d514-b780-768b-9802-b418dd7d9a91', '01a2d514-b6ee-75b6-b0fc-328edd1f183f');
INSERT INTO public.scheduled_reports VALUES ('01a2d514-b780-768b-9802-b418dd7d9a91', 'Weekly uptime', true, 'uptime', 'weekly', '08:00', 1, 1, 'all', '[]', '["ops@example.com"]', NULL, NULL, NULL, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.sessions VALUES ('legacy', 1, NULL, NULL, 'YTowOnt9', 1798871234);
INSERT INTO public.status_page_monitor VALUES ('01a2d514-b774-7733-b898-0eb24bf8ef09', '01a2d514-b772-7093-a955-76113ed7ebcf', '01a2d514-b6ee-75b6-b0fc-328edd1f183f', 'Public', 0, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.status_pages VALUES ('01a2d514-b772-7093-a955-76113ed7ebcf', 'Legacy Status', 'legacy', NULL, 'Service status', 'Current status for customer-facing services.', NULL, NULL, NULL, NULL, 'dark', true, false, '$2y$04$vBrQu7cPXf5F9ItWgh9H5ODkNMca1YhgqICkx1PePEh7NPBkNG7pK', 30, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
INSERT INTO public.users VALUES (1, 'Legacy Admin', 'legacy@example.com', NULL, '$2y$04$.dgO4t8HsJ7ogfOjSEBvxucg4K3Oyc6ribRGQpBD2qxru7OaVV5nq', NULL, '2027-01-02 06:27:14', '2027-01-02 06:27:14');
SELECT pg_catalog.setval('public.failed_jobs_id_seq', 1, true);
SELECT pg_catalog.setval('public.jobs_id_seq', 4, true);
SELECT pg_catalog.setval('public.migrations_id_seq', 25, true);
SELECT pg_catalog.setval('public.personal_access_tokens_id_seq', 1, true);
SELECT pg_catalog.setval('public.users_id_seq', 1, true);
ALTER TABLE ONLY public.cache_locks
    ADD CONSTRAINT cache_locks_pkey PRIMARY KEY (key);
ALTER TABLE ONLY public.cache
    ADD CONSTRAINT cache_pkey PRIMARY KEY (key);
ALTER TABLE ONLY public.check_aggregates
    ADD CONSTRAINT check_aggregates_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.check_aggregates
    ADD CONSTRAINT check_aggregates_unique UNIQUE (monitor_id, probe_id, period_start, granularity);
ALTER TABLE ONLY public.check_results
    ADD CONSTRAINT check_results_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.failed_jobs
    ADD CONSTRAINT failed_jobs_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.failed_jobs
    ADD CONSTRAINT failed_jobs_uuid_unique UNIQUE (uuid);
ALTER TABLE ONLY public.incident_monitor
    ADD CONSTRAINT incident_monitor_pkey PRIMARY KEY (incident_id, monitor_id);
ALTER TABLE ONLY public.incident_updates
    ADD CONSTRAINT incident_updates_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.incidents
    ADD CONSTRAINT incidents_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.job_batches
    ADD CONSTRAINT job_batches_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.jobs
    ADD CONSTRAINT jobs_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.maintenance_window_monitor
    ADD CONSTRAINT maintenance_window_monitor_pkey PRIMARY KEY (maintenance_window_id, monitor_id);
ALTER TABLE ONLY public.maintenance_windows
    ADD CONSTRAINT maintenance_windows_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.migrations
    ADD CONSTRAINT migrations_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.monitor_conditions
    ADD CONSTRAINT monitor_conditions_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.monitor_notification_channel
    ADD CONSTRAINT monitor_notification_channel_pkey PRIMARY KEY (monitor_id, notification_channel_id);
ALTER TABLE ONLY public.monitor_probe
    ADD CONSTRAINT monitor_probe_pkey PRIMARY KEY (monitor_id, probe_id);
ALTER TABLE ONLY public.monitors
    ADD CONSTRAINT monitors_heartbeat_slug_unique UNIQUE (heartbeat_slug);
ALTER TABLE ONLY public.monitors
    ADD CONSTRAINT monitors_heartbeat_token_unique UNIQUE (heartbeat_token);
ALTER TABLE ONLY public.monitors
    ADD CONSTRAINT monitors_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.notification_channels
    ADD CONSTRAINT notification_channels_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.password_reset_tokens
    ADD CONSTRAINT password_reset_tokens_pkey PRIMARY KEY (email);
ALTER TABLE ONLY public.personal_access_tokens
    ADD CONSTRAINT personal_access_tokens_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.personal_access_tokens
    ADD CONSTRAINT personal_access_tokens_token_unique UNIQUE (token);
ALTER TABLE ONLY public.probes
    ADD CONSTRAINT probes_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.probes
    ADD CONSTRAINT probes_slug_unique UNIQUE (slug);
ALTER TABLE ONLY public.push_subscriptions
    ADD CONSTRAINT push_subscriptions_endpoint_hash_unique UNIQUE (endpoint_hash);
ALTER TABLE ONLY public.push_subscriptions
    ADD CONSTRAINT push_subscriptions_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.scheduled_report_monitor
    ADD CONSTRAINT scheduled_report_monitor_pkey PRIMARY KEY (scheduled_report_id, monitor_id);
ALTER TABLE ONLY public.scheduled_reports
    ADD CONSTRAINT scheduled_reports_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.status_page_monitor
    ADD CONSTRAINT status_page_monitor_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.status_page_monitor
    ADD CONSTRAINT status_page_monitor_status_page_id_monitor_id_unique UNIQUE (status_page_id, monitor_id);
ALTER TABLE ONLY public.status_pages
    ADD CONSTRAINT status_pages_custom_domain_unique UNIQUE (custom_domain);
ALTER TABLE ONLY public.status_pages
    ADD CONSTRAINT status_pages_pkey PRIMARY KEY (id);
ALTER TABLE ONLY public.status_pages
    ADD CONSTRAINT status_pages_slug_unique UNIQUE (slug);
ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_email_unique UNIQUE (email);
ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);
CREATE INDEX cache_expiration_index ON public.cache USING btree (expiration);
CREATE INDEX cache_locks_expiration_index ON public.cache_locks USING btree (expiration);
CREATE INDEX check_results_checked_at_index ON public.check_results USING btree (checked_at);
CREATE INDEX check_results_monitor_id_checked_at_id_index ON public.check_results USING btree (monitor_id, checked_at, id);
CREATE INDEX check_results_monitor_id_index ON public.check_results USING btree (monitor_id);
CREATE INDEX check_results_probe_id_index ON public.check_results USING btree (probe_id);
CREATE INDEX failed_jobs_connection_queue_failed_at_index ON public.failed_jobs USING btree (connection, queue, failed_at);
CREATE INDEX incident_monitor_monitor_id_index ON public.incident_monitor USING btree (monitor_id);
CREATE INDEX incident_updates_incident_id_index ON public.incident_updates USING btree (incident_id);
CREATE INDEX incident_updates_incident_id_posted_at_index ON public.incident_updates USING btree (incident_id, posted_at);
CREATE INDEX incidents_status_page_id_index ON public.incidents USING btree (status_page_id);
CREATE INDEX incidents_status_page_id_started_at_index ON public.incidents USING btree (status_page_id, started_at);
CREATE INDEX jobs_queue_index ON public.jobs USING btree (queue);
CREATE INDEX maintenance_window_monitor_monitor_id_index ON public.maintenance_window_monitor USING btree (monitor_id);
CREATE INDEX maintenance_windows_ends_at_index ON public.maintenance_windows USING btree (ends_at);
CREATE INDEX maintenance_windows_starts_at_index ON public.maintenance_windows USING btree (starts_at);
CREATE INDEX monitor_conditions_monitor_id_sort_index ON public.monitor_conditions USING btree (monitor_id, sort);
CREATE INDEX monitor_notification_channel_notification_channel_id_index ON public.monitor_notification_channel USING btree (notification_channel_id);
CREATE INDEX monitor_probe_probe_id_index ON public.monitor_probe USING btree (probe_id);
CREATE INDEX monitors_enabled_next_check_at_index ON public.monitors USING btree (enabled, next_check_at);
CREATE INDEX monitors_next_check_at_index ON public.monitors USING btree (next_check_at);
CREATE INDEX personal_access_tokens_expires_at_index ON public.personal_access_tokens USING btree (expires_at);
CREATE INDEX personal_access_tokens_tokenable_type_tokenable_id_index ON public.personal_access_tokens USING btree (tokenable_type, tokenable_id);
CREATE INDEX scheduled_reports_next_run_at_index ON public.scheduled_reports USING btree (next_run_at);
CREATE INDEX sessions_last_activity_index ON public.sessions USING btree (last_activity);
CREATE INDEX sessions_user_id_index ON public.sessions USING btree (user_id);
CREATE INDEX status_page_monitor_monitor_id_index ON public.status_page_monitor USING btree (monitor_id);
ALTER TABLE ONLY public.check_aggregates
    ADD CONSTRAINT check_aggregates_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.check_results
    ADD CONSTRAINT check_results_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.check_results
    ADD CONSTRAINT check_results_probe_id_foreign FOREIGN KEY (probe_id) REFERENCES public.probes(id) ON DELETE SET NULL;
ALTER TABLE ONLY public.incident_monitor
    ADD CONSTRAINT incident_monitor_incident_id_foreign FOREIGN KEY (incident_id) REFERENCES public.incidents(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.incident_monitor
    ADD CONSTRAINT incident_monitor_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.incident_updates
    ADD CONSTRAINT incident_updates_incident_id_foreign FOREIGN KEY (incident_id) REFERENCES public.incidents(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.incidents
    ADD CONSTRAINT incidents_status_page_id_foreign FOREIGN KEY (status_page_id) REFERENCES public.status_pages(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.maintenance_window_monitor
    ADD CONSTRAINT maintenance_window_monitor_maintenance_window_id_foreign FOREIGN KEY (maintenance_window_id) REFERENCES public.maintenance_windows(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.maintenance_window_monitor
    ADD CONSTRAINT maintenance_window_monitor_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.monitor_conditions
    ADD CONSTRAINT monitor_conditions_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.monitor_notification_channel
    ADD CONSTRAINT monitor_notification_channel_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.monitor_notification_channel
    ADD CONSTRAINT monitor_notification_channel_notification_channel_id_foreign FOREIGN KEY (notification_channel_id) REFERENCES public.notification_channels(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.monitor_probe
    ADD CONSTRAINT monitor_probe_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.monitor_probe
    ADD CONSTRAINT monitor_probe_probe_id_foreign FOREIGN KEY (probe_id) REFERENCES public.probes(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.push_subscriptions
    ADD CONSTRAINT push_subscriptions_notification_channel_id_foreign FOREIGN KEY (notification_channel_id) REFERENCES public.notification_channels(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.push_subscriptions
    ADD CONSTRAINT push_subscriptions_user_id_foreign FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE SET NULL;
ALTER TABLE ONLY public.scheduled_report_monitor
    ADD CONSTRAINT scheduled_report_monitor_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.scheduled_report_monitor
    ADD CONSTRAINT scheduled_report_monitor_scheduled_report_id_foreign FOREIGN KEY (scheduled_report_id) REFERENCES public.scheduled_reports(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.status_page_monitor
    ADD CONSTRAINT status_page_monitor_monitor_id_foreign FOREIGN KEY (monitor_id) REFERENCES public.monitors(id) ON DELETE CASCADE;
ALTER TABLE ONLY public.status_page_monitor
    ADD CONSTRAINT status_page_monitor_status_page_id_foreign FOREIGN KEY (status_page_id) REFERENCES public.status_pages(id) ON DELETE CASCADE;
