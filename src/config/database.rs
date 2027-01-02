use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/laravel"),
        )
        .apply_env(env);

    // Rows written by the PHP app hold whole-second timestamps, so match them unless told otherwise...
    let time_precision = env.get("DB_TIME_PRECISION").unwrap_or(0);
    for connection in database.connections.values_mut() {
        connection.time_precision = time_precision;
    }

    database
}
