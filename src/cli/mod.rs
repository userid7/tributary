use std::path::PathBuf;

use crate::api;
use crate::store::sqlite::Db;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Serve,
    UserCreate {
        username: String,
        display_name: Option<String>,
        site_admin: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub data_dir: PathBuf,
    pub bind: String,
    pub base_url: String,
    pub max_upload_mb: u64,
    pub smtp_url: Option<String>,
    pub smtp_from: Option<String>,
    pub trust_proxy: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let non_empty = |key: &str| get(key).filter(|v| !v.is_empty());

        let data_dir = PathBuf::from(non_empty("TRIB_DATA_DIR").unwrap_or_else(|| "./data".into()));
        let bind = non_empty("TRIB_BIND").unwrap_or_else(|| "127.0.0.1:8080".into());
        let base_url = non_empty("TRIB_BASE_URL").unwrap_or_else(|| format!("http://{bind}"));
        let max_upload_mb = match non_empty("TRIB_MAX_UPLOAD_MB") {
            Some(raw) => {
                let n: u64 = raw
                    .parse()
                    .map_err(|_| format!("invalid TRIB_MAX_UPLOAD_MB: {raw}"))?;
                if n == 0 {
                    return Err("TRIB_MAX_UPLOAD_MB must be greater than 0".into());
                }
                n
            }
            None => 25,
        };
        let smtp_url = non_empty("TRIB_SMTP_URL");
        let smtp_from = non_empty("TRIB_SMTP_FROM");
        let trust_proxy = non_empty("TRIB_TRUST_PROXY").as_deref() == Some("1");

        Ok(Self {
            data_dir,
            bind,
            base_url,
            max_upload_mb,
            smtp_url,
            smtp_from,
            trust_proxy,
        })
    }
}

pub fn parse_command<I, S>(args: I) -> Result<Command, ()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args
        .into_iter()
        .skip(1)
        .map(|a| a.as_ref().to_string())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["serve"] => Ok(Command::Serve),
        ["user", "create", rest @ ..] => {
            let (mut username, mut display_name, mut site_admin) = (None, None, false);
            let mut it = rest.iter();
            while let Some(&arg) = it.next() {
                match arg {
                    "--site-admin" => site_admin = true,
                    "--display-name" => display_name = Some(it.next().ok_or(())?.to_string()),
                    a if !a.starts_with('-') && username.is_none() => {
                        username = Some(a.to_string())
                    }
                    _ => return Err(()),
                }
            }
            Ok(Command::UserCreate {
                username: username.ok_or(())?,
                display_name,
                site_admin,
            })
        }
        _ => Err(()),
    }
}

pub fn run() -> i32 {
    let Ok(cmd) = parse_command(std::env::args()) else {
        eprintln!(
            "usage: trib serve | trib user create [--site-admin] [--display-name <name>] <username>"
        );
        return 2;
    };

    match cmd {
        Command::UserCreate {
            username,
            display_name,
            site_admin,
        } => match user_create(&username, display_name.as_deref(), site_admin) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("error: {err}");
                1
            }
        },
        Command::Serve => {
            let cfg = match Config::from_env() {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("config error: {err}");
                    return 1;
                }
            };
            if let Err(err) = serve(cfg) {
                eprintln!("server error: {err}");
                return 1;
            }
            0
        }
    }
}

/// Asks twice on a terminal (no echo), or reads one line when stdin is piped.
fn read_password() -> Result<String, Box<dyn std::error::Error>> {
    use std::io::{BufRead, IsTerminal};
    if !std::io::stdin().is_terminal() {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_string());
    }
    let first = rpassword::prompt_password("Password: ")?;
    if first != rpassword::prompt_password("Repeat password: ")? {
        return Err("passwords do not match".into());
    }
    Ok(first)
}

fn user_create(
    username: &str,
    display_name: Option<&str>,
    site_admin: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = Config::from_env()?;
    let password = read_password()?;
    let db = Db::open(cfg.data_dir.join("tributary.db"))?;
    db.migrate()?;
    create_user(
        &db,
        username,
        display_name.unwrap_or(username),
        &password,
        site_admin,
    )?;
    eprintln!(
        "created {}{username}",
        if site_admin { "site admin " } else { "user " }
    );
    Ok(())
}

/// Blocking: the CLI has no runtime of its own. The audit event names the CLI as actor.
fn create_user(
    db: &Db,
    username: &str,
    display_name: &str,
    password: &str,
    site_admin: bool,
) -> crate::domain::Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| crate::domain::Error::Storage(Box::new(e)))?;
    let now = crate::api::now();
    let (username, display_name, password) = (
        username.to_string(),
        display_name.to_string(),
        password.to_string(),
    );
    rt.block_on(db.write(move |tx| {
        crate::domain::auth::create_user(tx, &username, &display_name, &password, site_admin, now)
            .map(|_| ())
    }))
}

fn serve(cfg: Config) -> Result<(), Box<dyn std::error::Error>> {
    let db_path = cfg.data_dir.join("tributary.db");
    let db = Db::open(&db_path)?;
    db.migrate()?;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(8)
        .build()?;

    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
        let smtp_configured = cfg.smtp_url.is_some() && cfg.smtp_from.is_some();
        eprintln!(
            "trib listening on http://{} (base_url={}, data={}, max_upload_mb={}, trust_proxy={}, smtp={})",
            cfg.bind,
            cfg.base_url,
            cfg.data_dir.display(),
            cfg.max_upload_mb,
            cfg.trust_proxy,
            smtp_configured
        );
        let app = api::router(
            db,
            api::ApiConfig {
                base_url: cfg.base_url.clone(),
                trust_proxy: cfg.trust_proxy,
            },
        )?;
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn parse_command_accepts_only_serve() {
        assert_eq!(parse_command(["trib", "serve"]), Ok(Command::Serve));
        assert_eq!(parse_command(["trib"]), Err(()));
        assert_eq!(parse_command(["trib", "user"]), Err(()));
        assert_eq!(parse_command(["trib", "user", "create"]), Err(()));
        assert_eq!(parse_command(["trib", "serve", "extra"]), Err(()));
        assert_eq!(parse_command(["trib", "--help"]), Err(()));
    }

    #[test]
    fn parse_user_create_flags() {
        assert_eq!(
            parse_command(["trib", "user", "create", "--site-admin", "alice"]),
            Ok(Command::UserCreate {
                username: "alice".into(),
                display_name: None,
                site_admin: true
            })
        );
        assert_eq!(
            parse_command(["trib", "user", "create", "bob", "--display-name", "Bob B"]),
            Ok(Command::UserCreate {
                username: "bob".into(),
                display_name: Some("Bob B".into()),
                site_admin: false
            })
        );
        assert_eq!(parse_command(["trib", "user", "create", "a", "b"]), Err(()));
        assert_eq!(
            parse_command(["trib", "user", "create", "a", "--nope"]),
            Err(())
        );
    }

    #[test]
    fn create_user_cli_path_makes_an_admin_with_a_local_audit_event() {
        let db = Db::open_in_memory().unwrap();
        create_user(&db, "alice", "Alice", "a long enough password", true).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (user, events) = rt
            .block_on(db.read(|tx| Ok((tx.user_by_name("alice")?.unwrap(), tx.audit_events(5)?))))
            .unwrap();
        assert!(user.is_site_admin);
        let e = &events[0].event;
        assert_eq!(e.action, "user.created");
        assert_eq!(
            (e.actor_id, e.ip.clone(), e.actor_via.as_deref()),
            (None, None, Some("cli"))
        );
    }

    #[test]
    fn config_uses_spec_defaults() {
        let cfg = Config::from_lookup(|_| None).unwrap();
        assert_eq!(cfg.data_dir, PathBuf::from("./data"));
        assert_eq!(cfg.bind, "127.0.0.1:8080");
        assert_eq!(cfg.base_url, "http://127.0.0.1:8080");
        assert_eq!(cfg.max_upload_mb, 25);
        assert_eq!(cfg.smtp_url, None);
        assert_eq!(cfg.smtp_from, None);
        assert!(!cfg.trust_proxy);
    }

    #[test]
    fn config_reads_env_overrides_and_validates() {
        let env: HashMap<&str, &str> = HashMap::from([
            ("TRIB_DATA_DIR", "/var/lib/trib"),
            ("TRIB_BIND", "0.0.0.0:9000"),
            ("TRIB_BASE_URL", "https://wiki.example.com"),
            ("TRIB_MAX_UPLOAD_MB", "50"),
            ("TRIB_SMTP_URL", "smtps://mail.example.com:465"),
            ("TRIB_SMTP_FROM", "wiki@example.com"),
            ("TRIB_TRUST_PROXY", "1"),
        ]);
        let cfg = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap();
        assert_eq!(cfg.data_dir, PathBuf::from("/var/lib/trib"));
        assert_eq!(cfg.bind, "0.0.0.0:9000");
        assert_eq!(cfg.base_url, "https://wiki.example.com");
        assert_eq!(cfg.max_upload_mb, 50);
        assert_eq!(
            cfg.smtp_url.as_deref(),
            Some("smtps://mail.example.com:465")
        );
        assert_eq!(cfg.smtp_from.as_deref(), Some("wiki@example.com"));
        assert!(cfg.trust_proxy);

        let bad = Config::from_lookup(|k| match k {
            "TRIB_MAX_UPLOAD_MB" => Some("not-a-number".into()),
            _ => None,
        });
        assert!(bad.is_err());

        let zero = Config::from_lookup(|k| match k {
            "TRIB_MAX_UPLOAD_MB" => Some("0".into()),
            _ => None,
        });
        assert!(zero.is_err());
    }
}
