use std::path::PathBuf;

use crate::api;
use crate::store::sqlite::Db;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Serve,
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
    let mut it = args.into_iter();
    let _bin = it.next();
    match (it.next().as_ref().map(AsRef::as_ref), it.next()) {
        (Some("serve"), None) => Ok(Command::Serve),
        _ => Err(()),
    }
}

pub fn run() -> i32 {
    let Ok(cmd) = parse_command(std::env::args()) else {
        eprintln!("usage: trib serve");
        return 2;
    };

    match cmd {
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
        axum::serve(listener, api::router(db))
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
        assert_eq!(parse_command(["trib", "serve", "extra"]), Err(()));
        assert_eq!(parse_command(["trib", "--help"]), Err(()));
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
