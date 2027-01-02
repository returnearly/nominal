use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::services::Sentry;
use crate::http::middleware::{HandleInertiaRequests, restrict_status_page_host};
use crate::mail::{SmtpMailer, SmtpSettings, SmtpTransport};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _env| {
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
        })
        .with_logging(|logging, config| {
            let sentry = config.section::<Sentry>();

            if sentry.dsn.is_some() && sentry.traces_sample_rate.is_some() {
                use tracing_subscriber::Layer;

                logging.layer(
                    sentry::integrations::tracing::SpanLayer::new()
                        .with_filter(tracing_subscriber::filter::LevelFilter::DEBUG),
                );
            }
        })
        .with_errors(|errors, config| {
            if config.section::<Sentry>().dsn.is_some() {
                errors.capture_backtraces(true).report_all(crate::reporting::report);
            }
        })
        .booted(|app| async move {
            let bundle = app.config().section::<crate::config::Nominal>().ca_bundle.clone();
            if let Some(path) = bundle.as_deref().map(str::trim).filter(|path| !path.is_empty()) {
                crate::checking::trust_ca_bundle(path).map_err(|error| laravel::Error::msg(error.to_string()))?;
            }

            app.resolve::<crate::reporting::Reporter>().await.map(drop)
        })
        .with_services(|app| {
            app.singleton(|app| async move { Ok(crate::reporting::start(app.config().section::<Sentry>())) });

            app.mail().extend("smtp", async |app, _mailer| {
                let mailer = app.config().section::<SmtpMailer>();

                Ok(SmtpTransport::new(SmtpSettings::from_mailer(mailer)))
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::stateless::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            // Status pages answer on any custom domain; `restrict_status_page_host` keeps those
            // hosts to their status page.
            middleware.trust_hosts(["*"]);

            let proxies = &config.section::<crate::config::Nominal>().trusted_proxies;
            if let Err(error) = middleware.try_trust_proxies(proxies) {
                panic!("TRUSTED_PROXIES is invalid: {error}");
            }
            middleware.append(restrict_status_page_host);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
