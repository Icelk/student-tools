use std::env;

use color_eyre::eyre::{Context as _, eyre};
use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, Tokio1Executor};
use sqlx::migrate::MigrateDatabase;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres};

#[derive(Clone, Debug)]
pub struct Config {
    pub base_path: String,
    pub public_base_url: String,
    pub frontend_url: String,
    pub cookie_secure: bool,
    pub session_days: i64,
}

#[derive(Clone)]
pub struct EmailSender {
    pub from: Mailbox,
    pub transport: AsyncSmtpTransport<Tokio1Executor>,
}

#[derive(Clone)]
pub struct Context {
    pub db: PgPool,
    pub config: Config,
    pub email_sender: Option<EmailSender>,
}

impl Context {
    pub async fn new() -> color_eyre::Result<Self> {
        let database_url = env::var("DATABASE_URL").wrap_err("DATABASE_URL is not set")?;
        if !Postgres::database_exists(&database_url)
            .await
            .wrap_err("Failed to check if database exists")?
        {
            Postgres::create_database(&database_url).await?;
        }
        let db = PgPoolOptions::new()
            .max_connections(20)
            .connect(&database_url)
            .await
            .wrap_err("failed to connect to PostgreSQL")?;
        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .wrap_err("failed to run database migrations")?;
        let database_name: String = sqlx::query_scalar("select current_database()")
            .fetch_one(&db)
            .await?;
        let persisted_sessions: i64 = sqlx::query_scalar("select count(*) from sessions")
            .fetch_one(&db)
            .await?;
        tracing::info!(%database_name, persisted_sessions, "connected to PostgreSQL");

        let smtp_host = env::var("SMTP_HOST").ok().filter(|value| !value.is_empty());
        let smtp_from = env::var("SMTP_FROM").ok().filter(|value| !value.is_empty());
        let email_sender = match (smtp_host, smtp_from) {
            (None, None) => None,
            (Some(smtp_host), Some(smtp_from)) => {
                let smtp_port = env::var("SMTP_PORT")
                    .unwrap_or_else(|_| "587".to_owned())
                    .parse()
                    .wrap_err("SMTP_PORT is invalid")?;
                let smtp_tls = env::var("SMTP_TLS").map_or(true, |value| value != "false");
                let mut transport = if smtp_tls {
                    AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&smtp_host)?
                        .port(smtp_port)
                } else {
                    AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp_host)
                        .port(smtp_port)
                };
                if let (Ok(username), Ok(password)) =
                    (env::var("SMTP_USERNAME"), env::var("SMTP_PASSWORD"))
                    && !username.is_empty()
                {
                    transport = transport.credentials(Credentials::new(username, password));
                }
                Some(EmailSender {
                    from: smtp_from
                        .parse()
                        .map_err(|error| eyre!("SMTP_FROM is invalid: {error}"))?,
                    transport: transport.build(),
                })
            }
            _ => {
                return Err(eyre!(
                    "SMTP_HOST and SMTP_FROM must either both be set or both be unset"
                ));
            }
        };

        let base_path = normalize_base_path(&env::var("BASE_PATH").unwrap_or_default())?;
        Ok(Self {
            db,
            email_sender,
            config: Config {
                public_base_url: env::var("PUBLIC_BASE_URL")
                    .unwrap_or_else(|_| format!("http://localhost:5173{base_path}"))
                    .trim_end_matches('/')
                    .to_owned(),
                frontend_url: env::var("FRONTEND_URL")
                    .unwrap_or_else(|_| format!("{base_path}/")),
                base_path,
                cookie_secure: env::var("COOKIE_SECURE").map_or(true, |v| v != "false"),
                session_days: env::var("SESSION_DAYS")
                    .unwrap_or_else(|_| "30".to_owned())
                    .parse()
                    .wrap_err("SESSION_DAYS is invalid")?,
            },
        })
    }

    pub fn for_openapi() -> color_eyre::Result<Self> {
        let db = PgPoolOptions::new().connect_lazy("postgres://localhost/budget")?;
        let base_path = normalize_base_path(&env::var("BASE_PATH").unwrap_or_default())?;
        Ok(Self {
            db,
            email_sender: None,
            config: Config {
                public_base_url: format!("http://localhost:5173{base_path}"),
                frontend_url: format!("{base_path}/"),
                base_path,
                cookie_secure: false,
                session_days: 30,
            },
        })
    }
}

fn normalize_base_path(value: &str) -> color_eyre::Result<String> {
    let value = value.trim();
    if value.is_empty() || value == "/" {
        return Ok(String::new());
    }
    if value.contains(['?', '#']) {
        return Err(eyre!("BASE_PATH must contain only URL path segments"));
    }
    Ok(format!("/{}", value.trim_matches('/')))
}
