//! Sends reported failures to Sentry when a DSN is configured.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use sentry::protocol::{Event, Exception, Frame, Level, Stacktrace};

use crate::config::services::Sentry;

/// Held here as well as on Sentry's hub, because a thread's hub may predate `start`.
static CLIENT: RwLock<Option<Arc<sentry::Client>>> = RwLock::new(None);

pub struct Reporter {
    _guard: Option<sentry::ClientInitGuard>,
}

impl Drop for Reporter {
    fn drop(&mut self) {
        if self._guard.is_some() {
            *CLIENT.write() = None;
        }
    }
}

pub fn start(config: &Sentry) -> Reporter {
    let Some(dsn) = config.dsn.as_deref() else {
        return Reporter { _guard: None };
    };

    if !matches!(sentry::IntoDsn::into_dsn(dsn), Ok(Some(_))) {
        tracing::warn!("The Sentry DSN is invalid, so error reporting is off.");

        return Reporter { _guard: None };
    }

    let mut options = sentry::ClientOptions::new()
        .dsn(dsn)
        .environment(config.environment.clone())
        .sample_rate(config.sample_rate)
        .send_default_pii(config.send_default_pii)
        .maybe_release(config.release.clone())
        .in_app_include(["app::"]);

    if config.release.is_none() {
        options = options.maybe_release(sentry::release_name!());
    }

    if let Some(rate) = config.traces_sample_rate {
        options = options.traces_sample_rate(rate);
    }

    let guard = sentry::init(options);
    let client = sentry::Hub::current().client();
    sentry::Hub::main().bind_client(client.clone());
    *CLIENT.write() = client;

    Reporter { _guard: Some(guard) }
}

pub fn is_enabled() -> bool {
    CLIENT.read().is_some()
}

pub fn report(error: &laravel::Error) {
    let Some(client) = CLIENT.read().clone() else {
        return;
    };

    client.capture_event(event(error), None);
}

pub fn flush() -> bool {
    let client = CLIENT.read().clone();

    client.is_some_and(|client| client.flush(Some(Duration::from_secs(5))))
}

fn event(error: &laravel::Error) -> Event<'static> {
    let message = error.to_string();
    let mut exceptions: Vec<Exception> = error
        .chain()
        .map(ToString::to_string)
        .filter(|cause| *cause != message)
        .map(|cause| Exception {
            ty: "Cause".into(),
            value: Some(cause),
            ..Exception::default()
        })
        .collect();

    // Sentry lists the outermost exception and the innermost frame last.
    exceptions.reverse();

    let frames: Vec<Frame> = error
        .frames()
        .into_iter()
        .rev()
        .map(|frame| Frame {
            function: frame.function,
            filename: frame.file,
            lineno: frame.line.map(u64::from),
            in_app: Some(frame.in_app),
            ..Frame::default()
        })
        .collect();

    exceptions.push(Exception {
        ty: error.type_name().rsplit("::").next().unwrap_or("Error").to_string(),
        value: Some(message),
        stacktrace: (!frames.is_empty()).then(|| Stacktrace {
            frames,
            ..Stacktrace::default()
        }),
        ..Exception::default()
    });

    Event {
        level: Level::Error,
        exception: exceptions.into(),
        culprit: error
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line())),
        ..Event::default()
    }
}
