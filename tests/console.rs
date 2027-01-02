use app::enums::MonitorType;
use app::models::{Monitor, Probe, User};
use laravel::model::create;
use laravel::queue;
use laravel::testing::MakesConsoleRequests;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test]
async fn schedules_the_nominal_commands(app: Application) -> laravel::Result<()> {
    let result = app.command("schedule:list --json").await;
    result.assert_successful();

    let tasks: Vec<Value> = serde_json::from_str(result.output().trim())?;
    let task = |name: &str| {
        tasks
            .iter()
            .find(|task| task["command"].as_str().is_some_and(|command| command.ends_with(name)))
            .unwrap_or_else(|| panic!("`{name}` is not scheduled: {tasks:#?}"))
    };

    let dispatch = task("nominal:dispatch-due-checks");
    assert_eq!(dispatch["expression"], "* * * * *");
    assert_eq!(dispatch["repeat_seconds"], 5);

    assert_eq!(task("nominal:rollup-aggregates")["expression"], "0 * * * *");
    assert_eq!(task("nominal:prune-results")["expression"], "0 * * * *");

    let reports = task("nominal:send-due-scheduled-reports");
    assert_eq!(reports["expression"], "* * * * *");
    assert_eq!(reports["repeat_seconds"], Value::Null);

    assert_eq!(tasks.len(), 4);

    Ok(())
}

#[laravel::test]
async fn dispatch_command_reports_how_many_checks_it_queued(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let east = create!(Probe {
        slug: "east",
        name: "East",
        queue: "east",
        enabled: true,
    })
    .await?;
    let api = create!(Monitor {
        name: "API",
        monitor_type: MonitorType::Http,
        target: "https://example.com",
        next_check_at: laravel::now().timestamp(),
    })
    .await?;
    api.probes().attach(&east).await?;

    app.command("nominal:dispatch-due-checks")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 1 checks.");
    queue.assert_pushed_times::<app::jobs::RunCheck>(1);

    app.command("nominal:dispatch-due-checks")
        .await
        .assert_successful()
        .assert_error_output_contains("Dispatched 0 checks.");

    Ok(())
}

#[laravel::test]
async fn maintenance_commands_report_their_counts(app: Application) -> laravel::Result<()> {
    app.command("nominal:rollup-aggregates")
        .await
        .assert_successful()
        .assert_error_output_contains("Wrote 0 aggregate rows.");
    app.command("nominal:prune-results")
        .await
        .assert_successful()
        .assert_error_output_contains("Pruned 0 check results.");
    app.command("nominal:send-due-scheduled-reports")
        .await
        .assert_successful()
        .assert_error_output_contains("Sent 0 scheduled reports.");

    Ok(())
}

#[laravel::test]
async fn ensure_admin_creates_one_login(app: Application) -> laravel::Result<()> {
    let first = app.command("nominal:ensure-admin").await;
    first
        .assert_successful()
        .assert_output_contains("Nominal admin login")
        .assert_output_contains("Email: admin@nominal.local");

    let password = first
        .output()
        .lines()
        .find_map(|line| line.trim().strip_prefix("Password: "))
        .expect("password line");
    assert_eq!(password.len(), 24);

    app.command("nominal:ensure-admin")
        .await
        .assert_successful()
        .assert_output_contains("Admin login already exists.")
        .assert_output_missing("Password:");
    assert_eq!(User::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn token_command_prints_a_sanctum_token(app: Application) -> laravel::Result<()> {
    app.command("nominal:token nobody@example.com")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("No user found for that email.");

    app.command("nominal:ensure-admin").await.assert_successful();

    let result = app.command("nominal:token admin@nominal.local --name ci").await;
    result.assert_successful();

    let token = result.output().trim();
    let (id, plain) = token.split_once('|').expect("id|token");
    assert!(id.parse::<i64>().is_ok(), "{token}");
    assert_eq!(plain.len(), 48);

    let name = laravel::db::table("personal_access_tokens")
        .select(["name"])
        .first::<String>()
        .await?;
    assert_eq!(name.as_deref(), Some("ci"));

    Ok(())
}

#[laravel::test]
async fn ready_command_fails_while_migrations_are_pending(app: Application) -> laravel::Result<()> {
    app.command("nominal:ready").await.assert_successful();

    laravel::db::query!("DELETE FROM migrations").delete().await?;

    app.command("nominal:ready").await.assert_failed();

    Ok(())
}
