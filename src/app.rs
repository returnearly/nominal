use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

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
        .with_services(|app| {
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
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // Status pages answer on any custom domain; `restrict_status_page_host` keeps those
            // hosts to their status page. Trust every proxy so `X-Forwarded-Host` is visible in
            // production behind Railway / load balancers.
            middleware.trust_hosts(["*"]);
            middleware.trust_proxies(["*"]);
            middleware.append(restrict_status_page_host);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
