SET FOREIGN_KEY_CHECKS=0;
CREATE TABLE `cache` (
  `key` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `value` mediumtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `expiration` bigint NOT NULL,
  PRIMARY KEY (`key`),
  KEY `cache_expiration_index` (`expiration`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `cache` VALUES ('laravel-cache-legacy','s:5:\"value\";',1798875356),('laravel-cache-nominal:metrics:counter:nominal_results_total:9639b765d0decdd7f28b17d50e5b451a','i:1;',2114234756),('laravel-cache-nominal:metrics:counter:nominal_results_total:eb399d26b74bbec1ea0473bff6e5e6f0','i:1;',2114234756),('laravel-cache-nominal:metrics:gauge:nominal_check_latency_ms:b043d1d866269eda1e33faa76611334d','i:0;',2114234756),('laravel-cache-nominal:metrics:gauge:nominal_monitor_up:b043d1d866269eda1e33faa76611334d','i:0;',2114234756),('laravel-cache-nominal:metrics:index','a:4:{s:78:\"nominal:metrics:counter:nominal_results_total:eb399d26b74bbec1ea0473bff6e5e6f0\";a:3:{s:4:\"type\";s:7:\"counter\";s:4:\"name\";s:21:\"nominal_results_total\";s:6:\"labels\";a:4:{s:7:\"monitor\";s:10:\"Legacy TCP\";s:4:\"type\";s:3:\"tcp\";s:7:\"success\";s:4:\"true\";s:6:\"region\";s:5:\"local\";}}s:73:\"nominal:metrics:gauge:nominal_monitor_up:b043d1d866269eda1e33faa76611334d\";a:3:{s:4:\"type\";s:5:\"gauge\";s:4:\"name\";s:18:\"nominal_monitor_up\";s:6:\"labels\";a:3:{s:7:\"monitor\";s:10:\"Legacy TCP\";s:4:\"type\";s:3:\"tcp\";s:6:\"region\";s:5:\"local\";}}s:79:\"nominal:metrics:gauge:nominal_check_latency_ms:b043d1d866269eda1e33faa76611334d\";a:3:{s:4:\"type\";s:5:\"gauge\";s:4:\"name\";s:24:\"nominal_check_latency_ms\";s:6:\"labels\";a:3:{s:7:\"monitor\";s:10:\"Legacy TCP\";s:4:\"type\";s:3:\"tcp\";s:6:\"region\";s:5:\"local\";}}s:78:\"nominal:metrics:counter:nominal_results_total:9639b765d0decdd7f28b17d50e5b451a\";a:3:{s:4:\"type\";s:7:\"counter\";s:4:\"name\";s:21:\"nominal_results_total\";s:6:\"labels\";a:4:{s:7:\"monitor\";s:10:\"Legacy TCP\";s:4:\"type\";s:3:\"tcp\";s:7:\"success\";s:5:\"false\";s:6:\"region\";s:5:\"local\";}}}',2114234756);
CREATE TABLE `cache_locks` (
  `key` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `owner` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `expiration` bigint NOT NULL,
  PRIMARY KEY (`key`),
  KEY `cache_locks_expiration_index` (`expiration`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE `check_aggregates` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `probe_id` char(36) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `period_start` timestamp NOT NULL,
  `granularity` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `up_count` int unsigned NOT NULL DEFAULT '0',
  `down_count` int unsigned NOT NULL DEFAULT '0',
  `avg_latency_ms` int unsigned DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `check_aggregates_unique` (`monitor_id`,`probe_id`,`period_start`,`granularity`),
  CONSTRAINT `check_aggregates_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `check_aggregates` VALUES ('01a2d54a-773b-75e7-a6cf-14dbc90f5c5a','01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-768e-7f9d-b69e-ea0745fef9cd','2027-01-02 07:00:00','hour',1,1,0),('01a2d54a-773d-7ad4-8912-1cf27766b1b9','01a2d54a-76e1-7000-a7d2-9806249cafa1',NULL,'2027-01-02 07:00:00','hour',1,1,0),('01a2d54a-773f-7f26-b1c0-f0c6204c0843','01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-768e-7f9d-b69e-ea0745fef9cd','2027-01-02 00:00:00','day',1,1,0),('01a2d54a-7741-7953-a770-1f8fcda6b330','01a2d54a-76e1-7000-a7d2-9806249cafa1',NULL,'2027-01-02 00:00:00','day',1,1,0);
CREATE TABLE `check_results` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `probe_id` char(36) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `checked_at` timestamp NOT NULL,
  `success` tinyint(1) NOT NULL,
  `latency_ms` int unsigned DEFAULT NULL,
  `http_status` smallint unsigned DEFAULT NULL,
  `resolved_ip` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `certificate_expires_at` timestamp NULL DEFAULT NULL,
  `domain_expires_at` timestamp NULL DEFAULT NULL,
  `message` text COLLATE utf8mb4_unicode_ci,
  `condition_results` json DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `check_results_monitor_id_index` (`monitor_id`),
  KEY `check_results_probe_id_index` (`probe_id`),
  KEY `check_results_checked_at_index` (`checked_at`),
  KEY `check_results_monitor_id_checked_at_id_index` (`monitor_id`,`checked_at`,`id`),
  CONSTRAINT `check_results_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE,
  CONSTRAINT `check_results_probe_id_foreign` FOREIGN KEY (`probe_id`) REFERENCES `probes` (`id`) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `check_results` VALUES ('01a2d54a-7718-7799-a5d4-1b708d7e1add','01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-768e-7f9d-b69e-ea0745fef9cd','2027-01-02 07:25:56',1,0,NULL,'127.0.0.1',NULL,NULL,NULL,'[{\"actual\": \"true\", \"passed\": true, \"expression\": \"[CONNECTED] == true\"}]'),('01a2d54a-772f-7fe7-8b8d-c2e44aec477e','01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-768e-7f9d-b69e-ea0745fef9cd','2027-01-02 07:25:56',0,0,NULL,NULL,NULL,NULL,'Connection refused','[{\"actual\": \"false\", \"passed\": false, \"expression\": \"[CONNECTED] == true\"}]');
CREATE TABLE `failed_jobs` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `uuid` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `connection` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `queue` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `payload` longtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `exception` longtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `failed_at` timestamp NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  UNIQUE KEY `failed_jobs_uuid_unique` (`uuid`),
  KEY `failed_jobs_connection_queue_failed_at_index` (`connection`,`queue`,`failed_at`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `failed_jobs` VALUES (1,'f477b20c-5d99-4e1c-8ee4-dc4a8bbf0877','database','default','{}','boom','2027-01-02 07:25:56');
CREATE TABLE `incident_monitor` (
  `incident_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  PRIMARY KEY (`incident_id`,`monitor_id`),
  KEY `incident_monitor_monitor_id_foreign` (`monitor_id`),
  CONSTRAINT `incident_monitor_incident_id_foreign` FOREIGN KEY (`incident_id`) REFERENCES `incidents` (`id`) ON DELETE CASCADE,
  CONSTRAINT `incident_monitor_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `incident_monitor` VALUES ('01a2d54a-774a-76fd-9193-114d46bfc0b9','01a2d54a-76a3-7c5e-b216-f1ced5b334be');
CREATE TABLE `incident_updates` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `incident_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `status` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `message` text COLLATE utf8mb4_unicode_ci NOT NULL,
  `posted_at` timestamp NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `incident_updates_incident_id_index` (`incident_id`),
  KEY `incident_updates_incident_id_posted_at_index` (`incident_id`,`posted_at`),
  CONSTRAINT `incident_updates_incident_id_foreign` FOREIGN KEY (`incident_id`) REFERENCES `incidents` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `incident_updates` VALUES ('01a2d54a-774c-7f60-9058-98154fd9eb7b','01a2d54a-774a-76fd-9193-114d46bfc0b9','investigating','Looking into it','2027-01-02 06:55:56','2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `incidents` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `status_page_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `title` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `status` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `impact` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `started_at` timestamp NOT NULL,
  `resolved_at` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `incidents_status_page_id_index` (`status_page_id`),
  KEY `incidents_status_page_id_started_at_index` (`status_page_id`,`started_at`),
  CONSTRAINT `incidents_status_page_id_foreign` FOREIGN KEY (`status_page_id`) REFERENCES `status_pages` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `incidents` VALUES ('01a2d54a-774a-76fd-9193-114d46bfc0b9','01a2d54a-7744-73fb-895d-556de1239d7c','Legacy Incident','investigating','minor','2027-01-02 06:25:56',NULL,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `job_batches` (
  `id` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `total_jobs` int NOT NULL,
  `pending_jobs` int NOT NULL,
  `failed_jobs` int NOT NULL,
  `failed_job_ids` longtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `options` mediumtext COLLATE utf8mb4_unicode_ci,
  `cancelled_at` int DEFAULT NULL,
  `created_at` int NOT NULL,
  `finished_at` int DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE `jobs` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `queue` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `payload` longtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `attempts` smallint unsigned NOT NULL,
  `reserved_at` int unsigned DEFAULT NULL,
  `available_at` int unsigned NOT NULL,
  `created_at` int unsigned NOT NULL,
  PRIMARY KEY (`id`),
  KEY `jobs_queue_index` (`queue`)
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `jobs` VALUES (1,'checks.local','{\"uuid\":\"24e289a8-f9c5-4b0f-8a75-32d7e405b02c\",\"displayName\":\"App\\\\Jobs\\\\RunCheckJob\",\"job\":\"Illuminate\\\\Queue\\\\CallQueuedHandler@call\",\"maxTries\":1,\"maxExceptions\":null,\"failOnTimeout\":false,\"countCrashesAsExceptions\":false,\"backoff\":null,\"timeout\":null,\"retryUntil\":null,\"deleteWhenMissingModels\":false,\"data\":{\"commandName\":\"App\\\\Jobs\\\\RunCheckJob\",\"command\":\"O:20:\\\"App\\\\Jobs\\\\RunCheckJob\\\":3:{s:9:\\\"monitorId\\\";s:36:\\\"01a2d54a-76a3-7c5e-b216-f1ced5b334be\\\";s:7:\\\"probeId\\\";s:36:\\\"01a2d54a-768e-7f9d-b69e-ea0745fef9cd\\\";s:5:\\\"queue\\\";s:12:\\\"checks.local\\\";}\",\"batchId\":null},\"createdAt\":1798874756,\"delay\":null}',0,NULL,1798874756,1798874756),(2,'checks.local','{\"uuid\":\"c6ec246f-f640-4dc2-8207-e925c01c4ab1\",\"displayName\":\"App\\\\Jobs\\\\RunCheckJob\",\"job\":\"Illuminate\\\\Queue\\\\CallQueuedHandler@call\",\"maxTries\":1,\"maxExceptions\":null,\"failOnTimeout\":false,\"countCrashesAsExceptions\":false,\"backoff\":null,\"timeout\":null,\"retryUntil\":null,\"deleteWhenMissingModels\":false,\"data\":{\"commandName\":\"App\\\\Jobs\\\\RunCheckJob\",\"command\":\"O:20:\\\"App\\\\Jobs\\\\RunCheckJob\\\":3:{s:9:\\\"monitorId\\\";s:36:\\\"01a2d54a-76c8-76f1-9c1d-8041c92df07a\\\";s:7:\\\"probeId\\\";s:36:\\\"01a2d54a-768e-7f9d-b69e-ea0745fef9cd\\\";s:5:\\\"queue\\\";s:12:\\\"checks.local\\\";}\",\"batchId\":null},\"createdAt\":1798874756,\"delay\":null}',0,NULL,1798874756,1798874756),(3,'checks.local','{\"uuid\":\"8d32bc9b-f5c4-4d74-a1e3-bb6b9fb264f3\",\"displayName\":\"App\\\\Jobs\\\\RunCheckJob\",\"job\":\"Illuminate\\\\Queue\\\\CallQueuedHandler@call\",\"maxTries\":1,\"maxExceptions\":null,\"failOnTimeout\":false,\"countCrashesAsExceptions\":false,\"backoff\":null,\"timeout\":null,\"retryUntil\":null,\"deleteWhenMissingModels\":false,\"data\":{\"commandName\":\"App\\\\Jobs\\\\RunCheckJob\",\"command\":\"O:20:\\\"App\\\\Jobs\\\\RunCheckJob\\\":3:{s:9:\\\"monitorId\\\";s:36:\\\"01a2d54a-76d2-731a-bb2a-173cda5818b2\\\";s:7:\\\"probeId\\\";s:36:\\\"01a2d54a-768e-7f9d-b69e-ea0745fef9cd\\\";s:5:\\\"queue\\\";s:12:\\\"checks.local\\\";}\",\"batchId\":null},\"createdAt\":1798874756,\"delay\":null}',0,NULL,1798874756,1798874756),(4,'checks.local','{\"uuid\":\"6c6b0af5-a1df-4796-8df5-467daeca9451\",\"displayName\":\"App\\\\Jobs\\\\RunCheckJob\",\"job\":\"Illuminate\\\\Queue\\\\CallQueuedHandler@call\",\"maxTries\":1,\"maxExceptions\":null,\"failOnTimeout\":false,\"countCrashesAsExceptions\":false,\"backoff\":null,\"timeout\":null,\"retryUntil\":null,\"deleteWhenMissingModels\":false,\"data\":{\"commandName\":\"App\\\\Jobs\\\\RunCheckJob\",\"command\":\"O:20:\\\"App\\\\Jobs\\\\RunCheckJob\\\":3:{s:9:\\\"monitorId\\\";s:36:\\\"01a2d54a-76e1-7000-a7d2-9806249cafa1\\\";s:7:\\\"probeId\\\";s:36:\\\"01a2d54a-768e-7f9d-b69e-ea0745fef9cd\\\";s:5:\\\"queue\\\";s:12:\\\"checks.local\\\";}\",\"batchId\":null},\"createdAt\":1798874756,\"delay\":null}',0,NULL,1798874756,1798874756);
CREATE TABLE `maintenance_window_monitor` (
  `maintenance_window_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  PRIMARY KEY (`maintenance_window_id`,`monitor_id`),
  KEY `maintenance_window_monitor_monitor_id_foreign` (`monitor_id`),
  CONSTRAINT `maintenance_window_monitor_maintenance_window_id_foreign` FOREIGN KEY (`maintenance_window_id`) REFERENCES `maintenance_windows` (`id`) ON DELETE CASCADE,
  CONSTRAINT `maintenance_window_monitor_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `maintenance_window_monitor` VALUES ('01a2d54a-774e-72b0-8160-b3655efb786d','01a2d54a-76a3-7c5e-b216-f1ced5b334be');
CREATE TABLE `maintenance_windows` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `title` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `message` text COLLATE utf8mb4_unicode_ci,
  `starts_at` timestamp NOT NULL,
  `ends_at` timestamp NULL DEFAULT NULL,
  `applies_to_all` tinyint(1) NOT NULL DEFAULT '0',
  `cancelled_at` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `maintenance_windows_starts_at_index` (`starts_at`),
  KEY `maintenance_windows_ends_at_index` (`ends_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `maintenance_windows` VALUES ('01a2d54a-774e-72b0-8160-b3655efb786d','Database upgrade','Expected downtime during the upgrade.','2027-01-02 05:25:56','2027-01-02 06:25:56',0,NULL,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `migrations` (
  `id` int unsigned NOT NULL AUTO_INCREMENT,
  `migration` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `batch` int NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=26 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `migrations` VALUES (1,'0001_01_01_000000_create_users_table',1),(2,'0001_01_01_000001_create_cache_table',1),(3,'0001_01_01_000002_create_jobs_table',1),(4,'2026_08_18_000001_create_nominal_tables',1),(5,'2026_08_18_211056_create_personal_access_tokens_table',1),(6,'2026_08_19_021500_add_next_check_at_and_uuid_check_keys',1),(7,'2026_08_20_000001_add_dns_query_fields_to_monitors',1),(8,'2026_08_20_000002_add_heartbeat_fields_to_monitors',1),(9,'2026_08_20_000003_make_check_results_probe_id_nullable',1),(10,'2026_08_20_000004_add_heartbeat_started_at_to_monitors',1),(11,'2026_08_20_000004_add_is_default_to_probes',1),(12,'2026_08_20_000005_add_proxy_url_to_monitors',1),(13,'2026_08_20_000005_add_tags_and_description_to_monitors',1),(14,'2026_08_20_000006_drop_group_from_monitors',1),(15,'2026_08_20_000007_create_status_pages_tables',1),(16,'2026_08_20_000008_create_maintenance_windows_tables',1),(17,'2026_08_20_000009_add_domain_expires_at_to_check_results',1),(18,'2026_08_21_000001_add_relation_and_lookup_indexes',1),(19,'2026_08_21_000002_add_heartbeat_slug_to_monitors',1),(20,'2026_10_02_000001_index_recent_check_results',1),(21,'2026_10_08_000001_add_minimum_open_seconds_and_triggered_at',1),(22,'2026_10_08_000001_create_push_subscriptions_table',1),(23,'2026_10_08_120000_create_scheduled_reports_tables',1),(24,'2026_11_17_000001_backfill_heartbeat_slug_enabled',1),(25,'2026_11_29_000001_change_monitor_tags_to_jsonb',1);
CREATE TABLE `monitor_conditions` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `expression` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `sort` int unsigned NOT NULL DEFAULT '0',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `monitor_conditions_monitor_id_sort_index` (`monitor_id`,`sort`),
  CONSTRAINT `monitor_conditions_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `monitor_conditions` VALUES ('01a2d54a-76ad-79a1-8c84-b2a840a308d8','01a2d54a-76a3-7c5e-b216-f1ced5b334be','[STATUS] >= 200',0,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76af-765e-9d0b-912793ba7dab','01a2d54a-76a3-7c5e-b216-f1ced5b334be','[STATUS] <= 299',1,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76ca-72fd-ac8c-1c8c90a7f2d2','01a2d54a-76c8-76f1-9c1d-8041c92df07a','[STATUS] >= 200',0,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76ca-7e24-ac8c-1c8c910ca05e','01a2d54a-76c8-76f1-9c1d-8041c92df07a','[STATUS] <= 299',1,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76d3-7f06-a884-2e6dd9f1a5ab','01a2d54a-76d2-731a-bb2a-173cda5818b2','[DNS_RCODE] == NOERROR',0,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76e2-758d-8085-45e34e23c421','01a2d54a-76e1-7000-a7d2-9806249cafa1','[CONNECTED] == true',0,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `monitor_notification_channel` (
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `notification_channel_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `failure_threshold` int unsigned NOT NULL DEFAULT '3',
  `success_threshold` int unsigned NOT NULL DEFAULT '2',
  `send_on_resolved` tinyint(1) NOT NULL DEFAULT '1',
  `reminder_interval_seconds` int unsigned DEFAULT NULL,
  `triggered` tinyint(1) NOT NULL DEFAULT '0',
  `triggered_at` timestamp NULL DEFAULT NULL,
  `last_notified_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`monitor_id`,`notification_channel_id`),
  KEY `monitor_notification_channel_notification_channel_id_foreign` (`notification_channel_id`),
  CONSTRAINT `monitor_notification_channel_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE,
  CONSTRAINT `monitor_notification_channel_notification_channel_id_foreign` FOREIGN KEY (`notification_channel_id`) REFERENCES `notification_channels` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `monitor_notification_channel` VALUES ('01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-76f8-7666-af29-efa5be4c5cf6',1,2,1,NULL,0,NULL,NULL);
CREATE TABLE `monitor_probe` (
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `probe_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  PRIMARY KEY (`monitor_id`,`probe_id`),
  KEY `monitor_probe_probe_id_foreign` (`probe_id`),
  CONSTRAINT `monitor_probe_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE,
  CONSTRAINT `monitor_probe_probe_id_foreign` FOREIGN KEY (`probe_id`) REFERENCES `probes` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `monitor_probe` VALUES ('01a2d54a-76a3-7c5e-b216-f1ced5b334be','01a2d54a-768e-7f9d-b69e-ea0745fef9cd'),('01a2d54a-76c8-76f1-9c1d-8041c92df07a','01a2d54a-768e-7f9d-b69e-ea0745fef9cd'),('01a2d54a-76d2-731a-bb2a-173cda5818b2','01a2d54a-768e-7f9d-b69e-ea0745fef9cd'),('01a2d54a-76e1-7000-a7d2-9806249cafa1','01a2d54a-768e-7f9d-b69e-ea0745fef9cd');
CREATE TABLE `monitors` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `description` text COLLATE utf8mb4_unicode_ci,
  `tags` json DEFAULT NULL,
  `type` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT '1',
  `interval_seconds` int unsigned NOT NULL DEFAULT '60',
  `timeout_seconds` int unsigned NOT NULL DEFAULT '10',
  `ip_family` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'any',
  `target` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `method` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `request_headers` text COLLATE utf8mb4_unicode_ci,
  `request_body` text COLLATE utf8mb4_unicode_ci,
  `dns_query_name` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `dns_query_type` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `heartbeat_token` varchar(64) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `heartbeat_slug` varchar(64) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `heartbeat_slug_enabled` tinyint(1) NOT NULL DEFAULT '0',
  `follow_redirects` tinyint(1) NOT NULL DEFAULT '1',
  `verify_tls` tinyint(1) NOT NULL DEFAULT '1',
  `proxy_url` text COLLATE utf8mb4_unicode_ci,
  `status` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'pending',
  `last_checked_at` timestamp NULL DEFAULT NULL,
  `last_heartbeat_at` timestamp NULL DEFAULT NULL,
  `heartbeat_started_at` timestamp NULL DEFAULT NULL,
  `next_check_at` timestamp NULL DEFAULT NULL,
  `last_status_changed_at` timestamp NULL DEFAULT NULL,
  `consecutive_successes` int unsigned NOT NULL DEFAULT '0',
  `consecutive_failures` int unsigned NOT NULL DEFAULT '0',
  `retention_days` int unsigned NOT NULL DEFAULT '30',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `deleted_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `monitors_heartbeat_token_unique` (`heartbeat_token`),
  UNIQUE KEY `monitors_heartbeat_slug_unique` (`heartbeat_slug`),
  KEY `monitors_next_check_at_index` (`next_check_at`),
  KEY `monitors_enabled_next_check_at_index` (`enabled`,`next_check_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `monitors` VALUES ('01a2d54a-76a3-7c5e-b216-f1ced5b334be','Legacy HTTP','From PHP','[\"legacy\"]','http',1,60,10,'any','https://example.com','GET','eyJpdiI6IjZ6RmxaNEllSjBkSzY3TmFDUE8zWkE9PSIsInZhbHVlIjoiOFdvQmVkV1dtb0gyL2d3V2JMbklDUEl5Z0dwOEFtRnNLRzVHNDVjTXZVUT0iLCJtYWMiOiI5ODM0YWJlMTlmNGE5ZjcxNTBiNWQ2NWRlMDU2ODAwMTgxY2M2NDZmYWRkMzNmZTcyYzY3MGE5YjE0YmVkYzgyIiwidGFnIjoiIn0=',NULL,NULL,NULL,NULL,NULL,0,1,1,'eyJpdiI6IlEvTFN3VjlhR1JodGpEeXZwNnFLcXc9PSIsInZhbHVlIjoiYmVrSVdzNnBxVklkRlgzWGlOUVYvMVZ5NmJyNlRxdzhFRGQrT0FvVDRqQVYvcDFDaTJDbk9NNGV1WHFBSkVMSCIsIm1hYyI6IjAwN2RmY2YzZmI4ODcwNjJjZDhmMTQ3MjE4NGIzMTU4ZmYzYzNiYTNjYTIyYTBiZGViYTJjNmUwZDJiN2UxNDMiLCJ0YWciOiIifQ==','pending',NULL,NULL,NULL,'2027-01-02 07:26:56',NULL,0,0,30,'2027-01-02 07:25:56','2027-01-02 07:25:56',NULL),('01a2d54a-76c8-76f1-9c1d-8041c92df07a','Legacy GraphQL',NULL,'[]','graphql',1,60,10,'any','https://example.com/graphql','POST','eyJpdiI6IkhXOWFEa0JlQnpDU1BZRjRGR0F0d1E9PSIsInZhbHVlIjoiTlBFZVZsS25ZTTFFcHMvUm9LVjhHUT09IiwibWFjIjoiNmE2NzI3N2U2Yzk4YTJjZjNlMGMyYjA5YzQ1MDJhNTdhMDQ4NDg0NmFjODgzMmZlNDA1NzM0NWFjMmQ5OTg3YSIsInRhZyI6IiJ9','{ __typename }',NULL,NULL,NULL,NULL,0,1,1,NULL,'pending',NULL,NULL,NULL,'2027-01-02 07:26:56',NULL,0,0,30,'2027-01-02 07:25:56','2027-01-02 07:25:56',NULL),('01a2d54a-76d2-731a-bb2a-173cda5818b2','Legacy DNS',NULL,'[]','dns',1,60,10,'any','1.1.1.1',NULL,NULL,NULL,'example.com','MX',NULL,NULL,0,1,1,NULL,'pending',NULL,NULL,NULL,'2027-01-02 07:26:56',NULL,0,0,30,'2027-01-02 07:25:56','2027-01-02 07:25:56',NULL),('01a2d54a-76dd-7462-add1-716c4dc1de95','Legacy Heartbeat',NULL,'[]','heartbeat',1,60,10,'any','backup',NULL,NULL,NULL,NULL,NULL,'8i9MF2kGEkGZEk7MLvCFl29kFrribF9Cvzo1BN60TVCeolqO','legacy-backup',1,1,1,NULL,'pending',NULL,NULL,NULL,'2027-01-02 07:26:56',NULL,0,0,30,'2027-01-02 07:25:56','2027-01-02 07:25:56',NULL),('01a2d54a-76e1-7000-a7d2-9806249cafa1','Legacy TCP',NULL,'[]','tcp',1,60,10,'any','127.0.0.1:1',NULL,NULL,NULL,NULL,NULL,NULL,NULL,0,1,1,NULL,'down','2027-01-02 07:25:56',NULL,NULL,'2027-01-02 07:26:56','2027-01-02 07:25:56',0,1,30,'2027-01-02 07:25:56','2027-01-02 07:25:56',NULL),('01a2d54a-76f5-7449-8384-cd3c25926252','Legacy Deleted',NULL,'[]','http',1,60,10,'any','https://example.com/health','GET','eyJpdiI6IjhLR3RnaDRYSHI1ckQwSU9tOUNzSVE9PSIsInZhbHVlIjoiajlmRHlLTnd4NGZVRkRmNFhlUmFmdz09IiwibWFjIjoiMTMyNGViMWYwZWQ3NjExZmQwNTA0NzQ0MmZjYWIyOTJhYTlmYmVkZjI4ZDNjZjUwOTc5ZWNhMDE4NzJlMmU5MiIsInRhZyI6IiJ9',NULL,NULL,NULL,NULL,NULL,0,1,1,NULL,'pending',NULL,NULL,NULL,'2027-01-02 07:25:56',NULL,0,0,30,'2027-01-02 07:25:56','2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `notification_channels` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `type` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `config` text COLLATE utf8mb4_unicode_ci NOT NULL,
  `minimum_open_seconds` int unsigned NOT NULL DEFAULT '0',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `notification_channels` VALUES ('01a2d54a-76f8-7666-af29-efa5be4c5cf6','Legacy Hook','webhook','eyJpdiI6InNwVDNOTHdwblgweUVzbVUvNFZUcGc9PSIsInZhbHVlIjoiYzBpNGpIZUg2ai9Fd0U3MDZScmVlc2hNcUpnVTdhZnhkN2JZaUQzbTBpaERqTkxTS3dtb3RrWkZHY2JyNUhCMCIsIm1hYyI6IjZiODZiYmUzMTExYWRmMjQwMDNkYmM3MjMyMTk5YWJkY2Q2ZDA5YjJhNDJiNWRkNjg0YTUxMTJhODY0ZGY1NDYiLCJ0YWciOiIifQ==',0,'2027-01-02 07:25:56','2027-01-02 07:25:56'),('01a2d54a-76fe-7968-856d-316193753c35','Legacy Browser','web_push','eyJpdiI6IlBuOVMzYnN5bk10c1BXY1AxZ1d3Q2c9PSIsInZhbHVlIjoiUHVlMzc2VmpzT21FdDlZYWUwQ0V3U1VCZW04dDhzTUROMlhaRzhCaGFoN0E4T0RCUngxelEwQ0p4bzlBS3VYTGNxVC9ZblNKcjdtMkVlQ0s1YkdreEttQUhEeHdpNTY1bHl1S3R0WUcwMUJIRHhSVVZqVm1QMG1sQW1CZ1FOMUpUbmY5Mk94ZS9Xd0ljYkpPWlNRa0tVZ0szaWNJV294WmFFOHhac2xCdVNQOGhPV0w1aTBwWTVwN2U0MlJVbmFrdHoybXlIbGtqU25aYzBXS1l0cHJwb0F4V05uRG0xSGRONEpYQW02eFAveUhKQVV5bFdoSzlBOHAyRTZQTDlIQVFLVXdLTWpneG5Sdkp3YUVlMHhlRmtjUmJKZ20yNngvSTIwcEgxVXlGUkU9IiwibWFjIjoiNjc5MzUyNWZjNmQ5OTExOWMyMzQ3MjFkMGUyNWI1Y2RkZTE2ZDliZTkwNDQxMTI4M2JjNTAxYzI1ODdiNTM4ZCIsInRhZyI6IiJ9',0,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `password_reset_tokens` (
  `email` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `token` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`email`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
CREATE TABLE `personal_access_tokens` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `tokenable_type` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `tokenable_id` bigint unsigned NOT NULL,
  `name` text COLLATE utf8mb4_unicode_ci NOT NULL,
  `token` varchar(64) COLLATE utf8mb4_unicode_ci NOT NULL,
  `abilities` text COLLATE utf8mb4_unicode_ci,
  `last_used_at` timestamp NULL DEFAULT NULL,
  `expires_at` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `personal_access_tokens_token_unique` (`token`),
  KEY `personal_access_tokens_tokenable_type_tokenable_id_index` (`tokenable_type`,`tokenable_id`),
  KEY `personal_access_tokens_expires_at_index` (`expires_at`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `personal_access_tokens` VALUES (1,'App\\Models\\User',1,'legacy','01d30c7a5698e071b07a5a8885c8f62fb84b712a1531ada5798c638c289c384f','[\"*\"]',NULL,NULL,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `probes` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `slug` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `queue` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT '1',
  `is_default` tinyint(1) NOT NULL DEFAULT '0',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `probes_slug_unique` (`slug`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `probes` VALUES ('01a2d54a-768e-7f9d-b69e-ea0745fef9cd','local','Local','checks.local',1,1,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `push_subscriptions` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `notification_channel_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `user_id` bigint unsigned DEFAULT NULL,
  `endpoint` text COLLATE utf8mb4_unicode_ci NOT NULL,
  `endpoint_hash` varchar(64) COLLATE utf8mb4_unicode_ci NOT NULL,
  `public_key` varchar(512) COLLATE utf8mb4_unicode_ci NOT NULL,
  `auth_token` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `content_encoding` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'aes128gcm',
  `user_agent` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `push_subscriptions_endpoint_hash_unique` (`endpoint_hash`),
  KEY `push_subscriptions_notification_channel_id_foreign` (`notification_channel_id`),
  KEY `push_subscriptions_user_id_foreign` (`user_id`),
  CONSTRAINT `push_subscriptions_notification_channel_id_foreign` FOREIGN KEY (`notification_channel_id`) REFERENCES `notification_channels` (`id`) ON DELETE CASCADE,
  CONSTRAINT `push_subscriptions_user_id_foreign` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `push_subscriptions` VALUES ('01a2d54a-7702-7087-ab45-761bd63a309e','01a2d54a-76fe-7968-856d-316193753c35',1,'https://push.example.com/s/2f4e357d-0641-368f-8413-dbfe725b119e','a6eaee5b1a5d03cf9b09e31e609d6fd86da91c85bd0476e35587f968d6d8e1f2','16d7efa5ed983f6fbf35e37bf1b7442038b6999c19e9f1a32492aca7f4584757','5662793eb9541de594ebfc721d76ebb558a16d2c','aes128gcm','Mozilla/5.0','2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `scheduled_report_monitor` (
  `scheduled_report_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  PRIMARY KEY (`scheduled_report_id`,`monitor_id`),
  KEY `scheduled_report_monitor_monitor_id_foreign` (`monitor_id`),
  CONSTRAINT `scheduled_report_monitor_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE,
  CONSTRAINT `scheduled_report_monitor_scheduled_report_id_foreign` FOREIGN KEY (`scheduled_report_id`) REFERENCES `scheduled_reports` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `scheduled_report_monitor` VALUES ('01a2d54a-7751-71a5-b9a0-a538e7779e4d','01a2d54a-76a3-7c5e-b216-f1ced5b334be');
CREATE TABLE `scheduled_reports` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT '1',
  `type` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `cadence` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `send_time` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `weekday` tinyint unsigned DEFAULT NULL,
  `day_of_month` tinyint unsigned DEFAULT NULL,
  `scope` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `tags` json DEFAULT NULL,
  `recipients` json NOT NULL,
  `next_run_at` timestamp NULL DEFAULT NULL,
  `last_sent_at` timestamp NULL DEFAULT NULL,
  `last_error` text COLLATE utf8mb4_unicode_ci,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `scheduled_reports_next_run_at_index` (`next_run_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `scheduled_reports` VALUES ('01a2d54a-7751-71a5-b9a0-a538e7779e4d','Weekly uptime',1,'uptime','weekly','08:00',1,1,'all','[]','[\"ops@example.com\"]',NULL,NULL,NULL,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `sessions` (
  `id` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `user_id` bigint unsigned DEFAULT NULL,
  `ip_address` varchar(45) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `user_agent` text COLLATE utf8mb4_unicode_ci,
  `payload` longtext COLLATE utf8mb4_unicode_ci NOT NULL,
  `last_activity` int NOT NULL,
  PRIMARY KEY (`id`),
  KEY `sessions_user_id_index` (`user_id`),
  KEY `sessions_last_activity_index` (`last_activity`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `sessions` VALUES ('legacy',1,NULL,NULL,'YTowOnt9',1798874756);
CREATE TABLE `status_page_monitor` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `status_page_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `monitor_id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `public_name` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `sort` int unsigned NOT NULL DEFAULT '0',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `status_page_monitor_status_page_id_monitor_id_unique` (`status_page_id`,`monitor_id`),
  KEY `status_page_monitor_monitor_id_foreign` (`monitor_id`),
  CONSTRAINT `status_page_monitor_monitor_id_foreign` FOREIGN KEY (`monitor_id`) REFERENCES `monitors` (`id`) ON DELETE CASCADE,
  CONSTRAINT `status_page_monitor_status_page_id_foreign` FOREIGN KEY (`status_page_id`) REFERENCES `status_pages` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `status_page_monitor` VALUES ('01a2d54a-7748-7687-af6d-1e48929061e4','01a2d54a-7744-73fb-895d-556de1239d7c','01a2d54a-76a3-7c5e-b216-f1ced5b334be','Public',0,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `status_pages` (
  `id` char(36) COLLATE utf8mb4_unicode_ci NOT NULL,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `slug` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `custom_domain` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `headline` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `description` text COLLATE utf8mb4_unicode_ci,
  `logo_url` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `favicon_url` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `footer_text` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `custom_css` text COLLATE utf8mb4_unicode_ci,
  `theme` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'dark',
  `published` tinyint(1) NOT NULL DEFAULT '0',
  `show_targets` tinyint(1) NOT NULL DEFAULT '0',
  `password` varchar(255) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `refresh_seconds` int unsigned NOT NULL DEFAULT '30',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `status_pages_slug_unique` (`slug`),
  UNIQUE KEY `status_pages_custom_domain_unique` (`custom_domain`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `status_pages` VALUES ('01a2d54a-7744-73fb-895d-556de1239d7c','Legacy Status','legacy',NULL,'Service status','Current status for customer-facing services.',NULL,NULL,NULL,NULL,'dark',1,0,'$2y$04$KxWUpRcehpR4xsRzmL2TNeX7I0JXGq2tMrJ0l7GYdexEEigGSzGEe',30,'2027-01-02 07:25:56','2027-01-02 07:25:56');
CREATE TABLE `users` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `email` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `email_verified_at` timestamp NULL DEFAULT NULL,
  `password` varchar(255) COLLATE utf8mb4_unicode_ci NOT NULL,
  `remember_token` varchar(100) COLLATE utf8mb4_unicode_ci DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `users_email_unique` (`email`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
INSERT INTO `users` VALUES (1,'Legacy Admin','legacy@example.com',NULL,'$2y$04$j/Opni55wVWYHCHcUenbLuXT7bvIxoScZvb9Wl1Qh7MH3YrbjIz26',NULL,'2027-01-02 07:25:56','2027-01-02 07:25:56');
SET FOREIGN_KEY_CHECKS=1;
