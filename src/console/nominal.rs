use laravel::console::{Console, command};

use crate::actions;
use crate::models::User;

/// Dispatch due Nominal monitors to their probe queues
#[command("nominal:dispatch-due-checks")]
async fn dispatch_due_checks(console: &mut Console) -> laravel::Result<()> {
    let count = actions::dispatch_due_checks().await?;
    console.info(format!("Dispatched {count} checks."));

    Ok(())
}

/// Roll hourly and daily check results into aggregates
#[command("nominal:rollup-aggregates")]
async fn rollup_aggregates(console: &mut Console) -> laravel::Result<()> {
    let count = actions::rollup_check_aggregates(None).await?;
    console.info(format!("Wrote {count} aggregate rows."));

    Ok(())
}

/// Delete check results and aggregates older than each monitor retention window
#[command("nominal:prune-results")]
async fn prune_results(console: &mut Console) -> laravel::Result<()> {
    let count = actions::prune_check_results().await?;
    console.info(format!("Pruned {count} check results."));

    Ok(())
}

/// Send scheduled reports that are due
#[command("nominal:send-due-scheduled-reports")]
async fn send_due_scheduled_reports(console: &mut Console) -> laravel::Result<()> {
    let count = actions::send_due_scheduled_reports().await?;
    console.info(format!("Sent {count} scheduled reports."));

    Ok(())
}

/// Create the first admin login and print it once
#[command("nominal:ensure-admin")]
async fn ensure_admin(console: &mut Console) -> laravel::Result<()> {
    let Some(login) = actions::provision_initial_admin().await? else {
        console.line("Admin login already exists.");

        return Ok(());
    };

    console.line("");
    console.line("Nominal admin login");
    console.line(format!("Email: {}", login.email));
    console.line(format!("Password: {}", login.password));
    console.line("");

    Ok(())
}

/// Create an API token for GraphQL and Terraform
#[command("nominal:token")]
async fn token(
    email: String,
    #[arg(long, default_value = "terraform")] name: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(user) = User::query().filter(User::email.eq(email)).first().await? else {
        console.error("No user found for that email.");

        return Ok(1);
    };

    console.line(actions::create_api_token(&user, &name).await?);

    Ok(0)
}
