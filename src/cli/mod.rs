use std::path::PathBuf;

use crate::api;
use crate::store::sqlite::Db;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `trib --version`.
    Version,
    /// `trib --help` or `trib <command> --help`: the text to print, exit 0.
    Help(&'static str),
    /// A first word that is no command (`trib bogus`, `trib bogus --help`): name it, show the usage, exit 2.
    Unknown(String),
    Serve(ServeFlags),
    /// `trib mcp [--user <username>]`.
    Mcp {
        user: Option<String>,
    },
    UserCreate {
        username: String,
        display_name: Option<String>,
        site_admin: bool,
    },
    UserResetPassword {
        username: String,
        /// `--link`: make a one-time sign-in link instead of setting a temporary password.
        link: bool,
    },
    UserDeactivate {
        username: String,
    },
    UserCreateKey {
        username: String,
        name: String,
    },
    ImportObsidian {
        vault_dir: PathBuf,
        space: String,
        as_user: Option<String>,
    },
    Backup {
        dir: PathBuf,
    },
    ExportObsidian {
        space: String,
        dir: PathBuf,
    },
    Restore {
        dir: PathBuf,
    },
    ImportTracker {
        tracker: Tracker,
        file: PathBuf,
        space: String,
        as_user: Option<String>,
        users: Option<PathBuf>,
        dry_run: bool,
    },
}

/// The flags of `trib serve`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ServeFlags {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub no_login: bool,
    pub headless: bool,
}

impl ServeFlags {
    /// `TRIB_BIND` with the flags put over it.
    fn bind(&self, env: &str) -> String {
        if self.host.is_none() && self.port.is_none() {
            return env.to_string();
        }
        let (env_host, env_port) = env.rsplit_once(':').unwrap_or((env, "8080"));
        let host = match &self.host {
            Some(h) if h.contains(':') && !h.starts_with('[') => format!("[{h}]"),
            Some(h) => h.clone(),
            None => env_host.to_string(),
        };
        let port = self
            .port
            .map_or_else(|| env_port.to_string(), |p| p.to_string());
        format!("{host}:{port}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracker {
    Jira,
    Taiga,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub data_dir: PathBuf,
    pub bind: String,
    pub base_url: String,
    /// `TRIB_BASE_URL` was given: it is then the only trusted origin and the host in links.
    pub base_url_set: bool,
    pub max_upload_mb: u64,
    pub trust_proxy: bool,
    /// `TRIB_NO_LOGIN=1` or `--no-login`: no accounts, one owner (SPEC section 13).
    pub no_login: bool,
    /// `TRIB_HEADLESS=1` or `--headless`: no web app.
    pub headless: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let non_empty = |key: &str| get(key).filter(|v| !v.is_empty());

        let data_dir = PathBuf::from(non_empty("TRIB_DATA_DIR").unwrap_or_else(|| "./data".into()));
        let bind = non_empty("TRIB_BIND").unwrap_or_else(|| "127.0.0.1:8080".into());
        let given = non_empty("TRIB_BASE_URL");
        let base_url_set = given.is_some();
        let base_url = given.unwrap_or_else(|| match wildcard_port(&bind) {
            // `http://0.0.0.0` opens nowhere: build links on this machine's address.
            Some(port) => {
                let host = primary_ip().map_or_else(|| "127.0.0.1".into(), |ip| ip.to_string());
                http_origin(&host, port)
            }
            None => format!("http://{bind}"),
        });
        let max_upload_mb = match non_empty("TRIB_MAX_UPLOAD_MB") {
            Some(raw) => {
                let n: u64 = raw.parse().map_err(|_| {
                    format!("TRIB_MAX_UPLOAD_MB must be a whole number, not {raw}.")
                })?;
                if n == 0 {
                    return Err("TRIB_MAX_UPLOAD_MB must be greater than 0.".into());
                }
                n
            }
            None => 25,
        };
        let trust_proxy = non_empty("TRIB_TRUST_PROXY").as_deref() == Some("1");

        Ok(Self {
            data_dir,
            bind,
            base_url,
            base_url_set,
            max_upload_mb,
            trust_proxy,
            no_login: non_empty("TRIB_NO_LOGIN").as_deref() == Some("1"),
            headless: non_empty("TRIB_HEADLESS").as_deref() == Some("1"),
        })
    }
}

/// The port, when `bind` listens on every address (`0.0.0.0` or `::`).
fn wildcard_port(bind: &str) -> Option<u16> {
    bind.parse::<std::net::SocketAddr>()
        .ok()
        .filter(|a| a.ip().is_unspecified())
        .map(|a| a.port())
}

/// The address other machines reach this one at. Connecting a UDP socket only picks a route:
/// no packet is sent.
fn primary_ip() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// `http://host:port` as a browser writes an Origin (no `:80`).
fn http_origin(host: &str, port: u16) -> String {
    match port {
        80 => format!("http://{host}"),
        p => format!("http://{host}:{p}"),
    }
}

/// The local hosts of SPEC section 13: the loopback names and the primary (or bound) address.
fn serve_mode(cfg: &Config) -> api::ServeMode {
    let mut mode = api::ServeMode {
        no_login: cfg.no_login,
        headless: cfg.headless,
        ..Default::default()
    };
    let every_address = wildcard_port(&cfg.bind).filter(|_| !cfg.base_url_set);
    if every_address.is_none() && !cfg.no_login {
        return mode;
    }
    let mut names: Vec<String> = ["localhost", "127.0.0.1", "[::1]"].map(Into::into).into();
    match cfg.bind.parse::<std::net::SocketAddr>() {
        Ok(a) if a.ip().is_unspecified() => names.extend(primary_ip().map(|ip| ip.to_string())),
        Ok(a) if a.is_ipv6() => names.push(format!("[{}]", a.ip())),
        Ok(a) => names.push(a.ip().to_string()),
        Err(_) => {}
    }
    if let Some(port) = every_address {
        mode.local_origins = names.iter().map(|n| http_origin(n, port)).collect();
    }
    mode.local_hosts = names;
    mode
}

fn parse_serve(rest: &[&str]) -> Result<Command, ()> {
    let mut flags = ServeFlags::default();
    let mut it = rest.iter().peekable();
    while let Some(&arg) = it.next() {
        match arg {
            "-H" | "--host" => {
                let addr = it.next_if(|a| !a.starts_with('-'));
                flags.host = Some(addr.map_or("0.0.0.0", |a| a).to_string());
            }
            "-p" | "--port" => {
                let port = it.next().and_then(|p| p.parse().ok()).filter(|p| *p > 0);
                flags.port = Some(port.ok_or(())?);
            }
            "--no-login" => flags.no_login = true,
            "--headless" => flags.headless = true,
            _ => return Err(()),
        }
    }
    Ok(Command::Serve(flags))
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
    if matches!(args.as_slice(), ["--version"] | ["-V"]) {
        return Ok(Command::Version);
    }
    if let Some(&first) = args.first()
        && !first.starts_with('-')
        && !matches!(
            first,
            "serve" | "mcp" | "user" | "import" | "backup" | "restore" | "export"
        )
    {
        return Ok(Command::Unknown(first.to_string()));
    }
    if let Some(at) = args.iter().position(|a| matches!(*a, "--help" | "-h")) {
        return Ok(Command::Help(usage_for(&args[..at])));
    }
    match args.as_slice() {
        ["serve", rest @ ..] => parse_serve(rest),
        ["mcp"] => Ok(Command::Mcp { user: None }),
        ["mcp", "--user", name] if !name.starts_with('-') => Ok(Command::Mcp {
            user: Some((*name).to_string()),
        }),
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
        ["user", "reset-password", rest @ ..] => {
            let link = rest.contains(&"--link");
            match rest.iter().filter(|a| **a != "--link").collect::<Vec<_>>()[..] {
                [username] if !username.starts_with('-') && rest.len() <= 1 + usize::from(link) => {
                    Ok(Command::UserResetPassword {
                        username: (*username).to_string(),
                        link,
                    })
                }
                _ => Err(()),
            }
        }
        ["user", "deactivate", username] if !username.starts_with('-') => {
            Ok(Command::UserDeactivate {
                username: (*username).to_string(),
            })
        }
        ["user", "create-key", username, name] if !username.starts_with('-') => {
            Ok(Command::UserCreateKey {
                username: (*username).to_string(),
                name: (*name).to_string(),
            })
        }
        ["import", "obsidian", rest @ ..] => {
            let (mut vault_dir, mut space, mut as_user) = (None, None, None);
            let mut it = rest.iter();
            while let Some(&arg) = it.next() {
                match arg {
                    "--space" => {
                        if space.is_some() {
                            return Err(());
                        }
                        let val = it.next().ok_or(())?;
                        if val.starts_with('-') || val.trim().is_empty() {
                            return Err(());
                        }
                        space = Some((*val).to_string());
                    }
                    "--as" => {
                        if as_user.is_some() {
                            return Err(());
                        }
                        let val = it.next().ok_or(())?;
                        if val.starts_with('-') || val.trim().is_empty() {
                            return Err(());
                        }
                        as_user = Some((*val).to_string());
                    }
                    a if !a.starts_with('-') && vault_dir.is_none() => {
                        vault_dir = Some(PathBuf::from(a));
                    }
                    _ => return Err(()),
                }
            }
            Ok(Command::ImportObsidian {
                vault_dir: vault_dir.ok_or(())?,
                space: space.ok_or(())?,
                as_user,
            })
        }
        ["backup", dir] if !dir.starts_with('-') => Ok(Command::Backup {
            dir: PathBuf::from(dir),
        }),
        ["export", "obsidian", space, dir] if !space.starts_with('-') && !dir.starts_with('-') => {
            Ok(Command::ExportObsidian {
                space: (*space).to_string(),
                dir: PathBuf::from(dir),
            })
        }
        ["restore", dir] if !dir.starts_with('-') => Ok(Command::Restore {
            dir: PathBuf::from(dir),
        }),
        ["import", "jira", rest @ ..] => parse_tracker(Tracker::Jira, rest),
        ["import", "taiga", rest @ ..] => parse_tracker(Tracker::Taiga, rest),
        _ => Err(()),
    }
}

/// `<file> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]`.
fn parse_tracker(tracker: Tracker, rest: &[&str]) -> Result<Command, ()> {
    let (mut file, mut space, mut as_user, mut users, mut dry_run) =
        (None, None, None, None::<PathBuf>, false);
    let mut it = rest.iter();
    while let Some(&arg) = it.next() {
        match arg {
            "--dry-run" => dry_run = true,
            "--space" | "--as" | "--users" => {
                let val = it.next().ok_or(())?;
                if val.starts_with('-') || val.trim().is_empty() {
                    return Err(());
                }
                let taken = match arg {
                    "--space" => space.replace((*val).to_string()).is_some(),
                    "--as" => as_user.replace((*val).to_string()).is_some(),
                    _ => users.replace(PathBuf::from(val)).is_some(),
                };
                if taken {
                    return Err(());
                }
            }
            a if !a.starts_with('-') && file.is_none() => file = Some(PathBuf::from(a)),
            _ => return Err(()),
        }
    }
    Ok(Command::ImportTracker {
        tracker,
        file: file.ok_or(())?,
        space: space.ok_or(())?,
        as_user,
        users,
        dry_run,
    })
}

const USAGE: &str = "\
usage: trib <command> [options]

commands:
  serve                       run the server
  mcp                         serve an agent over standard input and output, with no server
  backup                      copy the database and files into a new folder
  restore                     put a backup back (stop the server first)
  export obsidian             write a space as a folder of Markdown notes
  user create                 make a user
  user reset-password         give a user a new temporary password or a sign-in link
  user deactivate             turn a user off
  user create-key             make an API key for a user, for an agent on this machine
  import obsidian             import a folder of Markdown notes
  import jira                 import a Jira CSV export
  import taiga                import a Taiga project export

Run `trib <command> --help` for one command, `trib --version` for the version.";

const SERVE_USAGE: &str = "\
usage: trib serve [-H [<addr>]] [-p <port>] [--no-login] [--headless]

Runs migrations, then serves the wiki.
  -H, --host [<addr>]  listen on <addr>; without <addr>, on every address (0.0.0.0)
  -p, --port <port>    listen on <port>
Both win over TRIB_BIND. Listening on every address without TRIB_BASE_URL, this machine's
own addresses are trusted and printed at startup.
  --no-login           no accounts: everyone who can reach the server acts as the owner
                       (the oldest active site admin, made if there are no users)
  --headless           no web app: only /mcp, /api, /files and /health

Settings come from environment variables:
  TRIB_DATA_DIR        data folder (default ./data)
  TRIB_BIND            listen address (default 127.0.0.1:8080)
  TRIB_BASE_URL        public address; https:// makes the login cookie Secure
  TRIB_MAX_UPLOAD_MB   largest attachment (default 25)
  TRIB_TRUST_PROXY     1 to trust X-Forwarded-For from a reverse proxy
  TRIB_NO_LOGIN        1 is the same as --no-login
  TRIB_HEADLESS        1 is the same as --headless";

const MCP_USAGE: &str = "\
usage: trib mcp [--user <username>]

MCP over standard input and output on TRIB_DATA_DIR, with no server, port or key. Your agent
starts it, for example in .mcp.json:
  {\"mcpServers\": {\"trib\": {\"command\": \"trib\", \"args\": [\"mcp\"],
    \"env\": {\"TRIB_DATA_DIR\": \"/path/to/data\"}}}}
  --user <username>    act as this user (default: the owner, the oldest active site admin;
                       made as `owner` if there are no users)
Answers carry web addresses only when TRIB_BASE_URL is set. It can run beside trib serve.";

const BACKUP_USAGE: &str = "\
usage: trib backup <dir>

Copies the database and the files folder of TRIB_DATA_DIR into <dir>. It is safe while
trib serve runs. <dir> must not exist yet, or be empty. Files are hard-linked where the
file system allows it, so a backup on the same disk costs little space.
Put the backup on another disk or machine to survive a disk failure.";

const RESTORE_USAGE: &str = "\
usage: trib restore <dir>

Puts a backup made by `trib backup` into TRIB_DATA_DIR. Stop trib serve and trib mcp first:
restore refuses while either runs. The backup is checked before anything changes. The current
database and files are moved to <data>/before-restore-<date>-<time>/, never deleted.";

const EXPORT_USAGE: &str = "\
usage: trib export obsidian <space-key> <dir>

Writes every page and ticket of a space as Markdown into <dir>, which must not exist yet or be
empty: pages in the tree's folders, tickets in tickets/, attachments in attachments/, links as
[[Title]], and YAML front matter with the ids and dates. The folder opens as an Obsidian vault.
Trashed pages are left out. Safe while trib serve runs.";

const USER_USAGE: &str = "\
usage: trib user <command>

commands:
  create <username>            make a user
  reset-password <username>    give a user a new temporary password or a sign-in link
  deactivate <username>        turn a user off
  create-key <username> <name> make an API key for a user

Run `trib user <command> --help` for one command.";

const IMPORT_USAGE: &str = "\
usage: trib import <source> <file> --space <key>

sources:
  obsidian <vault-dir>         import a folder of Markdown notes
  jira <export.csv>            import a Jira CSV export
  taiga <project-export.json>  import a Taiga project export

Run `trib import <source> --help` for one source.";

const USER_CREATE_USAGE: &str = "\
usage: trib user create [--site-admin] [--display-name <name>] <username>

Makes a user. It asks for the password (or reads one line from a pipe).
  --site-admin            make the user a site admin
  --display-name <name>   the name shown to others (default: the username)";

const USER_RESET_USAGE: &str = "\
usage: trib user reset-password [--link] <username>

Sets a new random temporary password, prints it once, and ends the user's sessions.
The user must choose a new password at the next login.
  --link   print a one-time sign-in link instead (<TRIB_BASE_URL>/welcome/<token>). The person
           opens it and chooses their own password. It works once and expires in 7 days.
           The current password and sessions are left alone, and the user's older links stop working.";

const USER_DEACTIVATE_USAGE: &str = "\
usage: trib user deactivate <username>

Turns the user off and ends their sessions. The last active site admin cannot be deactivated.";

const USER_CREATE_KEY_USAGE: &str = "\
usage: trib user create-key <username> <name>

Makes an API key for an active user and prints the secret once, on its own line, to standard
output, so a script can store it without showing it (for example in an environment variable an
MCP client reads). The key acts as the user; the audit log records it as made from the command
line. The user sees it under Profile, API keys and can revoke it there.";

const IMPORT_OBSIDIAN_USAGE: &str = "\
usage: trib import obsidian <vault-dir> --space <key> [--as <username>]

Imports the Markdown notes of a vault into an existing space.
  --space <key>      the space to import into
  --as <username>    the user the pages are saved as";

const IMPORT_TRACKER_USAGE: &str = "\
usage: trib import jira <export.csv> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]
       trib import taiga <project-export.json> --space <key> [--as <username>] [--users <map.csv>] [--dry-run]

Imports tickets into a space where tickets are on.
  --space <key>      the space to import into
  --as <username>    the user the tickets are saved as
  --users <map.csv>  maps the tracker's user names to usernames
  --dry-run          report what would happen and change nothing";

/// The help text for the command named by `words` (the arguments before `--help`).
fn usage_for(words: &[&str]) -> &'static str {
    match words {
        ["serve", ..] => SERVE_USAGE,
        ["mcp", ..] => MCP_USAGE,
        ["backup", ..] => BACKUP_USAGE,
        ["export", ..] => EXPORT_USAGE,
        ["restore", ..] => RESTORE_USAGE,
        ["user", "create", ..] => USER_CREATE_USAGE,
        ["user", "reset-password", ..] => USER_RESET_USAGE,
        ["user", "deactivate", ..] => USER_DEACTIVATE_USAGE,
        ["user", "create-key", ..] => USER_CREATE_KEY_USAGE,
        ["user", ..] => USER_USAGE,
        ["import", "obsidian", ..] => IMPORT_OBSIDIAN_USAGE,
        ["import", "jira" | "taiga", ..] => IMPORT_TRACKER_USAGE,
        ["import", ..] => IMPORT_USAGE,
        _ => USAGE,
    }
}

pub fn run() -> i32 {
    let Ok(cmd) = parse_command(std::env::args()) else {
        // The usage of the command that was tried, not the whole list.
        let tried: Vec<String> = std::env::args()
            .skip(1)
            .take_while(|a| !a.starts_with('-'))
            .collect();
        let tried: Vec<&str> = tried.iter().map(String::as_str).collect();
        eprintln!("{}", usage_for(&tried));
        return 2;
    };

    match cmd {
        Command::Version => {
            println!("trib {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Command::Help(text) => {
            println!("{text}");
            0
        }
        Command::Unknown(name) => {
            eprintln!("Unknown command: {name}\n\n{USAGE}");
            2
        }
        Command::UserCreate {
            username,
            display_name,
            site_admin,
        } => match user_create(&username, display_name.as_deref(), site_admin) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("error: {}", user_sentence(&*err, &username));
                1
            }
        },
        Command::UserResetPassword { username, link } => match user_reset_password(&username, link)
        {
            Ok(secret) => {
                println!("{secret}");
                0
            }
            Err(err) => {
                eprintln!("error: {}", user_sentence(&*err, &username));
                1
            }
        },
        Command::UserCreateKey { username, name } => match user_create_key(&username, &name) {
            Ok(secret) => {
                println!("{secret}");
                0
            }
            Err(err) => {
                eprintln!("error: {}", user_sentence(&*err, &username));
                1
            }
        },
        Command::UserDeactivate { username } => match user_deactivate(&username) {
            Ok(()) => 0,
            Err(err) => {
                eprintln!("error: {}", user_sentence(&*err, &username));
                1
            }
        },
        Command::ImportObsidian {
            vault_dir,
            space,
            as_user,
        } => match import_obsidian(&vault_dir, &space, as_user.as_deref()) {
            Ok(report) => {
                print!("{}", report.format());
                0
            }
            Err(err) => {
                eprintln!("error: {}", sentence(&*err));
                1
            }
        },
        Command::Backup { dir } => report_backup(&dir),
        Command::Restore { dir } => report_restore(&dir),
        Command::ExportObsidian { space, dir } => match export_obsidian(&space, &dir) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(e) => {
                let (refused, text) = match e.strip_prefix("Refused: ") {
                    Some(t) => (true, t),
                    None => (false, e.as_str()),
                };
                eprintln!("error: {text}");
                if refused { 2 } else { 1 }
            }
        },
        Command::ImportTracker {
            tracker,
            file,
            space,
            as_user,
            users,
            dry_run,
        } => match import_tracker(
            tracker,
            &file,
            &space,
            as_user.as_deref(),
            users.as_deref(),
            dry_run,
        ) {
            Ok(report) => {
                print!("{}", report.format());
                0
            }
            Err(err) => {
                eprintln!("error: {}", sentence(&*err));
                1
            }
        },
        Command::Mcp { user } => match mcp(user.as_deref()) {
            Ok(()) => 0,
            Err((code, message)) => {
                eprintln!("error: {message}");
                code
            }
        },
        Command::Serve(flags) => {
            let env = |k: &str| std::env::var(k).ok();
            let bind = flags.bind(
                &env("TRIB_BIND")
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "127.0.0.1:8080".into()),
            );
            let mut cfg = match Config::from_lookup(|k| match k {
                "TRIB_BIND" => Some(bind.clone()),
                _ => env(k),
            }) {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("config error: {err}");
                    return 1;
                }
            };
            cfg.no_login |= flags.no_login;
            cfg.headless |= flags.headless;
            if cfg.no_login
                && let Err((code, message)) = prepare_no_login(&cfg)
            {
                eprintln!("error: {message}");
                return code;
            }
            if let Err(err) = serve(cfg) {
                eprintln!("server error: {}", sentence(&*err));
                return 1;
            }
            0
        }
    }
}

/// An error as a sentence for the person at the terminal. Messages are written whole where they
/// are made, so names typed by the person (folders, usernames) are never re-cased.
fn sentence(err: &(dyn std::error::Error + 'static)) -> String {
    use crate::domain::Error;
    match err.downcast_ref::<Error>() {
        Some(Error::Invalid(m)) => m.to_string(),
        Some(Error::Storage(inner)) => format!("The database could not be used: {inner}."),
        _ => err.to_string(),
    }
}

/// `sentence` for the `trib user` commands, which are about one username.
fn user_sentence(err: &(dyn std::error::Error + 'static), username: &str) -> String {
    use crate::domain::{Error, auth::MIN_PASSWORD_CHARS};
    match err.downcast_ref::<Error>() {
        Some(Error::NotFound) => format!("There is no user called {username}."),
        Some(Error::Invalid("username taken")) => {
            format!("There is already a user called {username}. Pick another name.")
        }
        Some(Error::Invalid("password too short")) => {
            format!("The password is too short. Use at least {MIN_PASSWORD_CHARS} characters.")
        }
        _ => sentence(err),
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
        return Err("The passwords do not match.".into());
    }
    Ok(first)
}

/// Prints the result and picks the exit code: 2 when the request was refused, 1 when it broke.
fn finish<T>(result: Result<T, crate::store::backup::BackupError>, ok: impl FnOnce(T)) -> i32 {
    use crate::store::backup::BackupError;
    match result {
        Ok(v) => {
            ok(v);
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            if matches!(e, BackupError::Refused(_)) {
                2
            } else {
                1
            }
        }
    }
}

fn data_dir() -> Result<PathBuf, String> {
    Config::from_env().map(|c| c.data_dir)
}

/// Writes `site.backed_up` or `site.restored` into the database now in `data`. The backup or
/// restore itself worked, so a failure here is a warning, not a failed command.
fn note_in_audit_log(data: &std::path::Path, action: &'static str, dir: &std::path::Path) {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let dir = dir.display().to_string();
    let wrote = Db::open(data.join("tributary.db"))
        .map_err(|e| e.to_string())
        .and_then(|db| {
            db.migrate().map_err(|e| e.to_string())?;
            run_write(&db, move |tx, now| {
                crate::domain::audit::record_site_event(tx, action, &dir, now)
            })
            .map_err(|e| e.to_string())
        });
    if let Err(e) = wrote {
        eprintln!("warning: the audit log could not be updated: {e}");
    }
}

fn report_backup(dir: &std::path::Path) -> i32 {
    let data = match data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("config error: {e}");
            return 1;
        }
    };
    finish(crate::store::backup::backup(&data, dir), |s| {
        note_in_audit_log(&data, crate::domain::audit::SITE_BACKED_UP, dir);
        println!(
            "Backed up to {}: database {} KB, {} file{}{}.",
            dir.display(),
            s.db_bytes.div_ceil(1024),
            s.files,
            if s.files == 1 { "" } else { "s" },
            if s.hard_linked && s.files > 0 {
                " (hard-linked)"
            } else {
                ""
            }
        );
        println!(
            "To put it back: stop trib serve, then run `trib restore {}`.",
            dir.display()
        );
    })
}

fn report_restore(dir: &std::path::Path) -> i32 {
    let data = match data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("config error: {e}");
            return 1;
        }
    };
    let now = api::now();
    let stamp = format!(
        "{}-{:02}{:02}{:02}",
        crate::domain::tickets::sprints::date_from_days(now.div_euclid(86_400)).replace('-', ""),
        now.rem_euclid(86_400) / 3600,
        now.rem_euclid(3600) / 60,
        now.rem_euclid(60)
    );
    finish(crate::store::backup::restore(&data, dir, &stamp), |s| {
        // Into the restored database, after the copy: the restored log ends with the restore.
        note_in_audit_log(&data, crate::domain::audit::SITE_RESTORED, dir);
        println!(
            "Restored {}: database {} KB, {} file{}.",
            dir.display(),
            s.db_bytes.div_ceil(1024),
            s.files,
            if s.files == 1 { "" } else { "s" }
        );
        match s.moved_to {
            Some(p) => println!(
                "The data that was here before is in {}. Delete it when you are sure.",
                p.display()
            ),
            None => println!("There was no data here before."),
        }
        println!("Start trib serve again.");
    })
}

/// Writes the space into `dir`. A message starting `Refused: ` means nothing was written (exit 2).
fn export_obsidian(space: &str, dir: &std::path::Path) -> Result<String, String> {
    use crate::store::backup::{BackupError, require_empty_dir};
    require_empty_dir(dir).map_err(|e| match e {
        BackupError::Refused(m) => format!("Refused: {m}"),
        BackupError::Failed(m) => m,
    })?;
    let cfg = Config::from_env()?;
    let db = Db::open(cfg.data_dir.join("tributary.db")).map_err(|e| e.to_string())?;
    let key = space.to_string();
    let plan = run_write(&db, move |tx, now| {
        crate::domain::export::export_space(
            tx,
            crate::domain::users::Actor::Cli,
            &key,
            &crate::domain::auth::Client::default(),
            now,
        )
    })
    .map_err(|e| match e {
        crate::domain::Error::NotFound => {
            format!("Refused: There is no space with the key '{space}'.")
        }
        other => sentence(&other),
    })?;
    let blobs = crate::store::blobs::FsBlobs::new(cfg.data_dir.join("files"));
    let missing = crate::export::write_dir(dir, &plan, &blobs)
        .map_err(|e| format!("Cannot write {}: {e}", dir.display()))?;
    let mut out = format!(
        "Exported space {space}: {} files written to {}.",
        plan.entries.len() - missing.len(),
        dir.display()
    );
    for m in missing {
        out.push_str(&format!("\nMissing on disk, left out: {m}"));
    }
    Ok(out)
}

fn open_db() -> Result<Db, Box<dyn std::error::Error>> {
    let cfg = Config::from_env()?;
    let db = Db::open(cfg.data_dir.join("tributary.db"))?;
    db.migrate()?;
    Ok(db)
}

fn user_create(
    username: &str,
    display_name: Option<&str>,
    site_admin: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let db = open_db()?;
    let password = new_user_password(&db, username, read_password)?;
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

/// Checks the name before asking for a password, so a taken or bad name is what gets reported.
fn new_user_password(
    db: &Db,
    username: &str,
    ask: impl FnOnce() -> Result<String, Box<dyn std::error::Error>>,
) -> Result<String, Box<dyn std::error::Error>> {
    let name = username.to_string();
    run_write(db, move |tx, _| {
        crate::domain::auth::check_username(&name)?;
        match tx.user_by_name(&name)? {
            Some(_) => Err(crate::domain::Error::Invalid("username taken")),
            None => Ok(()),
        }
    })?;
    ask()
}

/// The temporary password, or with `link` the sign-in link, to print once.
fn user_reset_password(username: &str, link: bool) -> Result<String, Box<dyn std::error::Error>> {
    let db = open_db()?;
    if link {
        let url = make_sign_in_link(&db, username, &Config::from_env()?.base_url)?;
        eprintln!("sign-in link for {username}; it works once and expires in 7 days, copy it now");
        return Ok(url);
    }
    let pw = reset_user_password(&db, username)?;
    eprintln!("reset password for {username}; copy it now, it will not be shown again");
    Ok(pw)
}

fn user_create_key(username: &str, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let db = open_db()?;
    make_key(&db, username, name)
}

fn make_key(db: &Db, username: &str, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let who = username.to_string();
    // A deactivated user is `NotFound` to the domain; here it must not read as "no such user".
    if run_write(db, move |tx, _| {
        Ok(tx
            .user_by_name(&who)?
            .is_some_and(|u| u.deactivated_at.is_some()))
    })? {
        return Err(format!("The user {username} is deactivated, so no key was made.").into());
    }
    let (username, name) = (username.to_string(), name.to_string());
    let (token, secret) = run_write(db, move |tx, now| {
        crate::domain::tokens::create_token_for(tx, &username, &name, now)
    })?;
    eprintln!("made key \"{}\"", token.name);
    Ok(secret)
}

fn user_deactivate(username: &str) -> Result<(), Box<dyn std::error::Error>> {
    let db = open_db()?;
    deactivate_user(&db, username)?;
    eprintln!("deactivated {username}");
    Ok(())
}

fn import_obsidian(
    vault_dir: &std::path::Path,
    space: &str,
    as_user: Option<&str>,
) -> Result<crate::import::obsidian::ImportReport, Box<dyn std::error::Error>> {
    let cfg = Config::from_env()?;
    let db = Db::open(cfg.data_dir.join("tributary.db"))?;
    db.migrate()?;
    let blobs = crate::store::blobs::FsBlobs::new(cfg.data_dir.join("files"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let report = rt.block_on(crate::import::obsidian::import_vault(
        &db,
        &blobs,
        crate::import::obsidian::ImportConfig {
            vault_dir,
            space_key: space,
            as_user,
            max_upload_bytes: cfg.max_upload_mb * 1024 * 1024,
            now: api::now(),
        },
    ))?;
    Ok(report)
}

/// Reads the export file and the optional `--users` file, then plans and (unless `dry_run`)
/// writes the import. Nothing here opens a network connection.
fn import_tracker(
    tracker: Tracker,
    file: &std::path::Path,
    space: &str,
    as_user: Option<&str>,
    users: Option<&std::path::Path>,
    dry_run: bool,
) -> Result<crate::import::tracker::Report, Box<dyn std::error::Error>> {
    use crate::import::{jira, taiga, tracker as t};
    let bytes = std::fs::read(file).map_err(|e| format!("Cannot read {}: {e}", file.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let source = match tracker {
        Tracker::Jira => jira::read(&text)?,
        Tracker::Taiga => taiga::read(&text)?,
    };
    let users = match users {
        Some(p) => {
            let raw = std::fs::read(p).map_err(|e| format!("Cannot read {}: {e}", p.display()))?;
            t::parse_user_map(&String::from_utf8_lossy(&raw))?
        }
        None => Vec::new(),
    };
    let cfg = Config::from_env()?;
    let db = Db::open(cfg.data_dir.join("tributary.db"))?;
    db.migrate()?;
    let blobs = crate::store::blobs::FsBlobs::new(cfg.data_dir.join("files"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let report = rt.block_on(t::run(
        &db,
        Some(&blobs),
        source,
        t::Options {
            space_key: space,
            as_user,
            users,
            dry_run,
            max_upload_bytes: cfg.max_upload_mb * 1024 * 1024,
            now: api::now(),
        },
    ))?;
    Ok(report)
}

/// Before `--no-login` serves: makes the owner on an empty instance, and refuses a team
/// instance (exit 2).
fn prepare_no_login(cfg: &Config) -> Result<(), (i32, String)> {
    let failed = |e: &dyn std::error::Error| (1, e.to_string());
    let db = Db::open(cfg.data_dir.join("tributary.db")).map_err(|e| failed(&e))?;
    db.migrate().map_err(|e| failed(&e))?;
    check_no_login(&db)
}

fn check_no_login(db: &Db) -> Result<(), (i32, String)> {
    use crate::domain::users;
    let (active, has_admin) = run_write(db, |tx, now| {
        users::create_owner_if_empty(tx, now)?;
        Ok((
            users::active_user_count(tx)?,
            users::oldest_site_admin(tx)?.is_some(),
        ))
    })
    .map_err(|e| (1, sentence(&e)))?;
    if active > 1 {
        return Err((
            2,
            format!(
                "--no-login is for one person, and there are {active} active users here. Deactivate the others with `trib user deactivate <username>`, or start without --no-login."
            ),
        ));
    }
    if !has_admin {
        return Err((
            2,
            "--no-login needs an active site admin. Make one with `trib user create --site-admin <username>`.".into(),
        ));
    }
    Ok(())
}

/// Who `trib mcp` acts as: `--user`, else the owner. A missing or deactivated user is exit 2.
fn stdio_user(db: &Db, name: Option<&str>) -> Result<crate::domain::UserId, (i32, String)> {
    use crate::domain::users;
    let wanted = name.map(str::to_string);
    let found = run_write(db, move |tx, now| {
        users::create_owner_if_empty(tx, now)?;
        match wanted {
            Some(n) => Ok(tx.user_by_name(&n)?.filter(|u| u.deactivated_at.is_none())),
            None => users::oldest_site_admin(tx),
        }
    })
    .map_err(|e| (1, sentence(&e)))?;
    found.map(|u| u.id).ok_or_else(|| {
        let message = match name {
            Some(n) => format!("There is no active user called {n}."),
            None => "There is no active site admin. Make one with `trib user create --site-admin <username>`, or pass --user.".into(),
        };
        (2, message)
    })
}

/// `trib mcp`. Standard output belongs to JSON-RPC: everything else goes to standard error.
fn mcp(user: Option<&str>) -> Result<(), (i32, String)> {
    let failed = |e: &dyn std::fmt::Display| (1, e.to_string());
    let cfg = Config::from_env().map_err(|e| (1, e))?;
    let db = Db::open(cfg.data_dir.join("tributary.db")).map_err(|e| failed(&e))?;
    db.migrate().map_err(|e| failed(&e))?;
    let user = stdio_user(&db, user)?;
    let wiki = crate::mcp::Wiki::stdio(
        db,
        cfg.base_url_set.then_some(cfg.base_url.as_str()),
        std::sync::Arc::new(crate::store::blobs::FsBlobs::new(
            cfg.data_dir.join("files"),
        )),
        cfg.max_upload_mb * 1024 * 1024,
        user,
    );
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(8)
        .build()
        .map_err(|e| failed(&e))?;
    rt.block_on(wiki.serve_session(rmcp::transport::stdio()))
        .map_err(|e| failed(&e))
}

/// Without sign-in, whoever reaches the address is the owner.
fn no_login_warning(cfg: &Config) -> Option<&'static str> {
    (cfg.no_login && !is_loopback_bind(&cfg.bind)).then_some(
        "warning: --no-login on a non-loopback address: anyone who can reach this address has full admin rights.",
    )
}

fn run_write<T: Send + 'static>(
    db: &Db,
    f: impl FnOnce(&mut dyn crate::store::Tx, i64) -> crate::domain::Result<T> + Send + 'static,
) -> crate::domain::Result<T> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| crate::domain::Error::Storage(Box::new(e)))?;
    let now = crate::api::now();
    rt.block_on(db.write(move |tx| f(tx, now)))
}

/// Blocking: the CLI has no runtime of its own. The audit event names the CLI as actor.
fn create_user(
    db: &Db,
    username: &str,
    display_name: &str,
    password: &str,
    site_admin: bool,
) -> crate::domain::Result<()> {
    let (username, display_name, password) = (
        username.to_string(),
        display_name.to_string(),
        password.to_string(),
    );
    run_write(db, move |tx, now| {
        crate::domain::auth::create_user(tx, &username, &display_name, &password, site_admin, now)
            .map(|_| ())
    })
}

fn reset_user_password(db: &Db, username: &str) -> crate::domain::Result<String> {
    let username = username.to_string();
    let res = run_write(db, move |tx, now| {
        crate::domain::users::reset_password(
            tx,
            crate::domain::users::Actor::Cli,
            &username,
            &crate::domain::auth::Client::default(),
            now,
        )
    })?;
    Ok(res.temporary_password)
}

fn make_sign_in_link(db: &Db, username: &str, base_url: &str) -> crate::domain::Result<String> {
    let username = username.to_string();
    let (_, link) = run_write(db, move |tx, now| {
        crate::domain::welcome::make_link(
            tx,
            crate::domain::users::Actor::Cli,
            &username,
            &crate::domain::auth::Client::default(),
            now,
        )
    })?;
    Ok(crate::domain::welcome::link_url(base_url, &link.token))
}

fn deactivate_user(db: &Db, username: &str) -> crate::domain::Result<()> {
    let username = username.to_string();
    run_write(db, move |tx, now| {
        crate::domain::users::deactivate(
            tx,
            crate::domain::users::Actor::Cli,
            &username,
            &crate::domain::auth::Client::default(),
            now,
        )
        .map(|_| ())
    })
}

fn is_loopback_bind(bind: &str) -> bool {
    bind.parse::<std::net::SocketAddr>()
        .map_or_else(|_| bind.starts_with("localhost:"), |a| a.ip().is_loopback())
}

/// Plain http on a reachable address: login works (the cookie is not Secure) but nothing is encrypted.
fn plain_http_warning(cfg: &Config) -> Option<&'static str> {
    (!cfg.no_login && cfg.base_url.starts_with("http://") && !is_loopback_bind(&cfg.bind)).then_some(
        "warning: TRIB_BASE_URL is http:// and the server listens on a non-loopback address. Browsers on other machines can log in, but passwords and pages travel unencrypted. Put Tributary behind HTTPS and set TRIB_BASE_URL to the https:// address.",
    )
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
        eprintln!(
            "trib listening on http://{} (base_url={}, data={}, max_upload_mb={}, trust_proxy={})",
            cfg.bind,
            cfg.base_url,
            cfg.data_dir.display(),
            cfg.max_upload_mb,
            cfg.trust_proxy
        );
        if let Some(port) = wildcard_port(&cfg.bind) {
            eprintln!("Local: {}", http_origin("127.0.0.1", port));
            if let Some(ip) = primary_ip() {
                eprintln!("Network: {}", http_origin(&ip.to_string(), port));
            }
        }
        if let Some(w) = no_login_warning(&cfg) {
            eprintln!("{w}");
        }
        if let Some(w) = plain_http_warning(&cfg) {
            eprintln!("{w}");
        }
        let mode = serve_mode(&cfg);
        let app = api::router_with_mode(
            db,
            api::ApiConfig {
                base_url: cfg.base_url.clone(),
                trust_proxy: cfg.trust_proxy,
            },
            api::FilesConfig {
                dir: cfg.data_dir.join("files"),
                max_upload_bytes: cfg.max_upload_mb * 1024 * 1024,
            },
            mode,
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
        assert_eq!(
            parse_command(["trib", "serve"]),
            Ok(Command::Serve(ServeFlags::default()))
        );
        assert_eq!(parse_command(["trib"]), Err(()));
        assert_eq!(parse_command(["trib", "user"]), Err(()));
        assert_eq!(parse_command(["trib", "user", "create"]), Err(()));
        assert_eq!(parse_command(["trib", "serve", "extra"]), Err(()));
        // Bare `trib` is a usage error (exit 2); asking for help is not.
    }

    #[test]
    fn version_and_help_parse() {
        assert_eq!(parse_command(["trib", "--version"]), Ok(Command::Version));
        assert_eq!(parse_command(["trib", "-V"]), Ok(Command::Version));
        assert_eq!(parse_command(["trib", "--help"]), Ok(Command::Help(USAGE)));
        assert_eq!(parse_command(["trib", "-h"]), Ok(Command::Help(USAGE)));
        assert_eq!(
            parse_command(["trib", "serve", "--help"]),
            Ok(Command::Help(SERVE_USAGE))
        );
        assert_eq!(
            parse_command(["trib", "user", "create", "--help"]),
            Ok(Command::Help(USER_CREATE_USAGE))
        );
        assert_eq!(
            parse_command(["trib", "import", "taiga", "--help"]),
            Ok(Command::Help(IMPORT_TRACKER_USAGE))
        );
        assert_eq!(
            parse_command(["trib", "user", "--help"]),
            Ok(Command::Help(USER_USAGE))
        );
        // An unknown first word is named in the message, with or without --help (exit 2).
        let unknown = || Ok(Command::Unknown("bogus".to_string()));
        assert_eq!(parse_command(["trib", "bogus"]), unknown());
        assert_eq!(parse_command(["trib", "bogus", "--help"]), unknown());
        assert_eq!(parse_command(["trib", "bogus", "sub", "-h"]), unknown());
    }

    #[test]
    fn a_command_missing_its_arguments_shows_its_own_usage() {
        for (words, usage) in [
            (vec!["backup"], BACKUP_USAGE),
            (vec!["restore"], RESTORE_USAGE),
            (vec!["user"], USER_USAGE),
            (vec!["user", "create"], USER_CREATE_USAGE),
            (vec!["user", "frobnicate"], USER_USAGE),
            (vec!["import"], IMPORT_USAGE),
            (vec!["import", "jira"], IMPORT_TRACKER_USAGE),
            (vec!["export", "obsidian"], EXPORT_USAGE),
            (vec![], USAGE),
        ] {
            assert_eq!(usage_for(&words), usage, "{words:?}");
        }
        // They really are parse failures (exit 2), and --help is not (exit 0).
        assert_eq!(parse_command(["trib", "backup"]), Err(()));
        assert_eq!(parse_command(["trib", "user"]), Err(()));
        assert!(USER_USAGE.contains("reset-password") && USER_USAGE.contains("deactivate"));
    }

    #[test]
    fn user_errors_are_plain_sentences_and_the_name_is_checked_first() {
        let db = Db::open_in_memory().unwrap();
        create_user(&db, "rev5", "Rev", "a long enough password", false).unwrap();
        let say = |e: Box<dyn std::error::Error>, who: &str| user_sentence(&*e, who);

        let taken = new_user_password(&db, "rev5", || panic!("asked before checking the name"));
        assert_eq!(
            say(taken.unwrap_err(), "rev5"),
            "There is already a user called rev5. Pick another name."
        );
        let short = create_user(&db, "new", "New", "short", false).unwrap_err();
        assert_eq!(
            say(short.into(), "new"),
            "The password is too short. Use at least 12 characters."
        );
        for err in [
            reset_user_password(&db, "nosuch").unwrap_err().into(),
            deactivate_user(&db, "nosuch").unwrap_err().into(),
            make_key(&db, "nosuch", "k").unwrap_err(),
        ] {
            assert_eq!(say(err, "nosuch"), "There is no user called nosuch.");
        }
        assert_eq!(
            say(make_key(&db, "rev5", "").unwrap_err(), "rev5"),
            "Enter a name for the key."
        );
        deactivate_user(&db, "rev5").unwrap();
        assert_eq!(
            say(make_key(&db, "rev5", "k").unwrap_err(), "rev5"),
            "The user rev5 is deactivated, so no key was made."
        );
    }

    fn site_events(data: &std::path::Path) -> Vec<crate::store::AuditEvent> {
        let db = Db::open(data.join("tributary.db")).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(db.read(|tx| tx.audit_events(10)))
            .unwrap()
            .into_iter()
            .filter(|e| e.event.action.starts_with("site."))
            .collect()
    }

    #[test]
    fn a_backup_and_a_restore_are_written_to_the_audit_log() {
        let root = std::env::temp_dir().join(format!("trib-cli-audit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, bk) = (root.join("data"), root.join("bk"));
        let db = Db::open(data.join("tributary.db")).unwrap();
        create_user(&db, "alice", "Alice", "a long enough password", true).unwrap();
        drop(db);

        crate::store::backup::backup(&data, &bk).unwrap();
        note_in_audit_log(&data, crate::domain::audit::SITE_BACKED_UP, &bk);
        // A site admin finds it in Administration, Audit log.
        let db = Db::open(data.join("tributary.db")).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let page = rt
            .block_on(db.read(|tx| {
                let alice = tx.user_by_name("alice")?.unwrap();
                let filters = crate::domain::audit::AuditFilters {
                    action: Some("site.".into()),
                    ..Default::default()
                };
                crate::domain::audit::list_audit(
                    tx,
                    &alice,
                    crate::domain::audit::AuditScope::All,
                    &filters,
                    None,
                )
            }))
            .unwrap();
        assert_eq!(page.events.len(), 1);
        drop(db);
        let events = site_events(&data);
        assert_eq!(events.len(), 1);
        let e = &events[0].event;
        assert_eq!(
            (
                e.action.as_str(),
                e.actor_id,
                e.actor_via.as_deref(),
                e.space_id
            ),
            ("site.backed_up", None, Some("cli"), None)
        );
        let detail: serde_json::Value = serde_json::from_str(&e.detail).unwrap();
        assert!(detail["dir"].as_str().unwrap().ends_with("bk"), "{detail}");

        // The backup was taken before its own event, so restoring it loses the "backed up" line,
        // and the restore writes its own into the restored database.
        crate::store::backup::restore(&data, &bk, "20260101-000000").unwrap();
        assert!(site_events(&data).is_empty());
        note_in_audit_log(&data, crate::domain::audit::SITE_RESTORED, &bk);
        let events = site_events(&data);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event.action, "site.restored");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_backup_and_restore() {
        assert_eq!(
            parse_command(["trib", "backup", "out"]),
            Ok(Command::Backup { dir: "out".into() })
        );
        assert_eq!(
            parse_command(["trib", "restore", "out"]),
            Ok(Command::Restore { dir: "out".into() })
        );
        for args in [
            vec!["trib", "backup"],
            vec!["trib", "backup", "a", "b"],
            vec!["trib", "restore", "--force"],
        ] {
            assert_eq!(parse_command(args), Err(()));
        }
        assert_eq!(
            parse_command(["trib", "backup", "--help"]),
            Ok(Command::Help(BACKUP_USAGE))
        );
        assert_eq!(
            parse_command(["trib", "restore", "-h"]),
            Ok(Command::Help(RESTORE_USAGE))
        );
    }

    #[test]
    fn parse_export_obsidian() {
        assert_eq!(
            parse_command(["trib", "export", "obsidian", "eng", "out"]),
            Ok(Command::ExportObsidian {
                space: "eng".into(),
                dir: "out".into()
            })
        );
        for args in [
            vec!["trib", "export"],
            vec!["trib", "export", "obsidian", "eng"],
            vec!["trib", "export", "obsidian", "eng", "out", "more"],
            vec!["trib", "export", "obsidian", "--flag", "out"],
            vec!["trib", "export", "markdown", "eng", "out"],
        ] {
            assert_eq!(parse_command(args), Err(()));
        }
        assert_eq!(
            parse_command(["trib", "export", "obsidian", "--help"]),
            Ok(Command::Help(EXPORT_USAGE))
        );
    }

    #[test]
    fn plain_http_warning_only_for_http_on_a_reachable_bind() {
        let cfg = |bind: &str, base: &str| {
            Config::from_lookup(|k| match k {
                "TRIB_BIND" => Some(bind.into()),
                "TRIB_BASE_URL" => Some(base.into()),
                _ => None,
            })
            .unwrap()
        };
        assert!(plain_http_warning(&cfg("0.0.0.0:8080", "http://wiki.lan:8080")).is_some());
        assert!(plain_http_warning(&cfg("192.168.1.5:8080", "http://wiki.lan")).is_some());
        assert!(plain_http_warning(&cfg("127.0.0.1:8080", "http://127.0.0.1:8080")).is_none());
        assert!(plain_http_warning(&cfg("[::1]:8080", "http://localhost:8080")).is_none());
        assert!(plain_http_warning(&cfg("localhost:8080", "http://localhost:8080")).is_none());
        assert!(plain_http_warning(&cfg("0.0.0.0:8080", "https://wiki.example.com")).is_none());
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
    fn parse_user_create_key() {
        assert_eq!(
            parse_command(["trib", "user", "create-key", "bob", "Claude Code"]),
            Ok(Command::UserCreateKey {
                username: "bob".into(),
                name: "Claude Code".into()
            })
        );
        assert!(parse_command(["trib", "user", "create-key", "bob"]).is_err());
        assert_eq!(
            parse_command(["trib", "user", "create-key", "--help"]),
            Ok(Command::Help(USER_CREATE_KEY_USAGE))
        );
    }

    #[test]
    fn parse_user_reset_password_and_deactivate() {
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "bob"]),
            Ok(Command::UserResetPassword {
                username: "bob".into(),
                link: false
            })
        );
        for args in [
            ["trib", "user", "reset-password", "--link", "bob"],
            ["trib", "user", "reset-password", "bob", "--link"],
        ] {
            assert_eq!(
                parse_command(args),
                Ok(Command::UserResetPassword {
                    username: "bob".into(),
                    link: true
                })
            );
        }
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "--link"]),
            Err(())
        );
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "--link", "--link", "bob"]),
            Err(())
        );
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "--nope", "bob"]),
            Err(())
        );
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "--help"]),
            Ok(Command::Help(USER_RESET_USAGE))
        );
        assert_eq!(
            parse_command(["trib", "user", "deactivate", "bob"]),
            Ok(Command::UserDeactivate {
                username: "bob".into()
            })
        );
        assert_eq!(parse_command(["trib", "user", "reset-password"]), Err(()));
        assert_eq!(
            parse_command(["trib", "user", "reset-password", "a", "b"]),
            Err(())
        );
        assert_eq!(parse_command(["trib", "user", "deactivate"]), Err(()));
        assert_eq!(
            parse_command(["trib", "user", "deactivate", "--flag"]),
            Err(())
        );
    }

    #[test]
    fn reset_password_and_deactivate_cli_paths_use_cli_actor_and_domain_guards() {
        let db = Db::open_in_memory().unwrap();
        create_user(&db, "alice", "Alice", "a long enough password", true).unwrap();
        create_user(&db, "bob", "Bob", "a long enough password", false).unwrap();

        let temp_pw = reset_user_password(&db, "bob").unwrap();
        assert!(temp_pw.chars().count() >= 12);
        deactivate_user(&db, "bob").unwrap();

        // Last active site admin cannot be deactivated from CLI either.
        assert!(matches!(
            deactivate_user(&db, "alice"),
            Err(crate::domain::Error::Invalid(m)) if m.contains("active site admin")
        ));

        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (bob, events) = rt
            .block_on(db.read(|tx| Ok((tx.user_by_name("bob")?.unwrap(), tx.audit_events(10)?))))
            .unwrap();
        assert!(bob.must_change_password);
        assert!(bob.deactivated_at.is_some());

        let reset_ev = events
            .iter()
            .find(|e| e.event.action == "user.password_reset")
            .unwrap();
        assert_eq!(
            (
                reset_ev.event.actor_id,
                reset_ev.event.ip.clone(),
                reset_ev.event.actor_via.as_deref()
            ),
            (None, None, Some("cli"))
        );
        assert!(!reset_ev.event.detail.contains(&temp_pw));

        let deact_ev = events
            .iter()
            .find(|e| e.event.action == "user.deactivated")
            .unwrap();
        assert_eq!(
            (
                deact_ev.event.actor_id,
                deact_ev.event.ip.clone(),
                deact_ev.event.actor_via.as_deref()
            ),
            (None, None, Some("cli"))
        );
    }

    #[test]
    fn reset_password_link_prints_a_working_link_and_audits_it_as_the_command_line() {
        let db = Db::open_in_memory().unwrap();
        create_user(&db, "bob", "Bob", "a long enough password", false).unwrap();
        let url = make_sign_in_link(&db, "bob", "https://wiki.example.com/").unwrap();
        let token = url
            .strip_prefix("https://wiki.example.com/welcome/")
            .unwrap();
        assert_eq!(token.len(), 64);
        assert!(matches!(
            make_sign_in_link(&db, "nobody", "https://wiki.example.com"),
            Err(crate::domain::Error::NotFound)
        ));
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (name, events) = rt
            .block_on(db.read({
                let token = token.to_string();
                move |tx| {
                    Ok((
                        crate::domain::welcome::peek(tx, &token, crate::api::now())?,
                        tx.audit_events(5)?,
                    ))
                }
            }))
            .unwrap();
        assert_eq!(name.map(|w| w.0).as_deref(), Some("Bob"));
        let e = events
            .iter()
            .find(|e| e.event.action == "user.signin_link_created")
            .unwrap();
        assert_eq!(
            (
                e.event.actor_id,
                e.event.ip.clone(),
                e.event.actor_via.as_deref()
            ),
            (None, None, Some("cli"))
        );
        assert!(!e.event.detail.contains(token));
    }

    #[test]
    fn config_uses_spec_defaults() {
        let cfg = Config::from_lookup(|_| None).unwrap();
        assert_eq!(cfg.data_dir, PathBuf::from("./data"));
        assert_eq!(cfg.bind, "127.0.0.1:8080");
        assert_eq!(cfg.base_url, "http://127.0.0.1:8080");
        assert_eq!(cfg.max_upload_mb, 25);
        assert!(!cfg.trust_proxy);
    }

    #[test]
    fn config_reads_env_overrides_and_validates() {
        let env: HashMap<&str, &str> = HashMap::from([
            ("TRIB_DATA_DIR", "/var/lib/trib"),
            ("TRIB_BIND", "0.0.0.0:9000"),
            ("TRIB_BASE_URL", "https://wiki.example.com"),
            ("TRIB_MAX_UPLOAD_MB", "50"),
            ("TRIB_TRUST_PROXY", "1"),
        ]);
        let cfg = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap();
        assert_eq!(cfg.data_dir, PathBuf::from("/var/lib/trib"));
        assert_eq!(cfg.bind, "0.0.0.0:9000");
        assert_eq!(cfg.base_url, "https://wiki.example.com");
        assert_eq!(cfg.max_upload_mb, 50);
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

    #[test]
    fn parse_import_obsidian_flags() {
        assert_eq!(
            parse_command(["trib", "import", "obsidian", "./vault", "--space", "eng"]),
            Ok(Command::ImportObsidian {
                vault_dir: PathBuf::from("./vault"),
                space: "eng".into(),
                as_user: None,
            })
        );
        assert_eq!(
            parse_command([
                "trib",
                "import",
                "obsidian",
                "--space",
                "eng",
                "--as",
                "alice",
                "/tmp/my-vault"
            ]),
            Ok(Command::ImportObsidian {
                vault_dir: PathBuf::from("/tmp/my-vault"),
                space: "eng".into(),
                as_user: Some("alice".into()),
            })
        );
        assert_eq!(parse_command(["trib", "import", "obsidian"]), Err(()));
        assert_eq!(
            parse_command(["trib", "import", "obsidian", "./vault"]),
            Err(())
        );
        assert_eq!(
            parse_command(["trib", "import", "obsidian", "--space", "eng"]),
            Err(())
        );
        assert_eq!(
            parse_command([
                "trib",
                "import",
                "obsidian",
                "./vault",
                "--space",
                "eng",
                "--dry-run"
            ]),
            Err(())
        );
        assert_eq!(
            parse_command([
                "trib", "import", "obsidian", "./vault", "--space", "eng", "extra"
            ]),
            Err(())
        );
    }

    #[test]
    fn parse_import_tracker_flags() {
        assert_eq!(
            parse_command([
                "trib",
                "import",
                "jira",
                "x.csv",
                "--space",
                "eng",
                "--as",
                "bob",
                "--users",
                "map.csv",
                "--dry-run"
            ]),
            Ok(Command::ImportTracker {
                tracker: Tracker::Jira,
                file: PathBuf::from("x.csv"),
                space: "eng".into(),
                as_user: Some("bob".into()),
                users: Some(PathBuf::from("map.csv")),
                dry_run: true,
            })
        );
        assert_eq!(
            parse_command(["trib", "import", "jira", "--space", "eng", "x.csv"]),
            Ok(Command::ImportTracker {
                tracker: Tracker::Jira,
                file: PathBuf::from("x.csv"),
                space: "eng".into(),
                as_user: None,
                users: None,
                dry_run: false,
            })
        );
        assert_eq!(
            parse_command(["trib", "import", "taiga", "p.json", "--space", "eng"]),
            Ok(Command::ImportTracker {
                tracker: Tracker::Taiga,
                file: PathBuf::from("p.json"),
                space: "eng".into(),
                as_user: None,
                users: None,
                dry_run: false,
            })
        );
        for bad in [
            vec!["trib", "import", "jira"],
            vec!["trib", "import", "jira", "x.csv"],
            vec!["trib", "import", "jira", "--space", "eng"],
            vec!["trib", "import", "jira", "x.csv", "--space"],
            vec![
                "trib", "import", "jira", "x.csv", "--space", "eng", "--space", "ops",
            ],
            vec![
                "trib",
                "import",
                "jira",
                "x.csv",
                "--space",
                "eng",
                "--users",
                "--dry-run",
            ],
            vec!["trib", "import", "jira", "x.csv", "--space", "eng", "extra"],
        ] {
            assert_eq!(parse_command(bad.clone()), Err(()), "{bad:?}");
        }
    }

    #[test]
    fn serve_flags_parse_and_win_over_trib_bind() {
        let bind = |args: &[&str]| {
            let args: Vec<&str> = ["trib", "serve"].iter().chain(args).copied().collect();
            match parse_command(args) {
                Ok(Command::Serve(f)) => Ok(f.bind("10.0.0.5:9000")),
                other => Err(format!("{other:?}")),
            }
        };
        let ok = |s: &str| Ok::<_, String>(s.to_string());
        assert_eq!(bind(&[]), ok("10.0.0.5:9000"));
        assert_eq!(bind(&["-H"]), ok("0.0.0.0:9000"));
        assert_eq!(bind(&["--host", "192.168.1.2"]), ok("192.168.1.2:9000"));
        assert_eq!(bind(&["-H", "::"]), ok("[::]:9000"));
        assert_eq!(bind(&["-p", "81"]), ok("10.0.0.5:81"));
        assert_eq!(bind(&["-H", "-p", "81"]), ok("0.0.0.0:81"));
        assert_eq!(
            bind(&["--port", "81", "-H", "127.0.0.1"]),
            ok("127.0.0.1:81")
        );
        for bad in [&["-p"][..], &["-p", "0"], &["-p", "x"], &["extra"]] {
            assert!(bind(bad).is_err(), "{bad:?}");
        }
    }

    #[tokio::test]
    async fn every_address_without_a_base_url_trusts_its_own_origins() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;

        let cfg =
            Config::from_lookup(|k| (k == "TRIB_BIND").then(|| "0.0.0.0:8123".into())).unwrap();
        assert!(!cfg.base_url.contains("0.0.0.0"), "{}", cfg.base_url);
        let mode = serve_mode(&cfg);
        let api_cfg = api::ApiConfig {
            base_url: cfg.base_url.clone(),
            trust_proxy: false,
        };
        let app = api::router_with_mode(
            Db::open_in_memory().unwrap(),
            api_cfg,
            api::FilesConfig::default(),
            mode,
        )
        .unwrap();
        for (origin, ok) in [
            (cfg.base_url.as_str(), true),
            ("http://127.0.0.1:8123", true),
            ("http://localhost:8123", true),
            ("http://127.0.0.1:9999", false),
            ("http://evil.example:8123", false),
        ] {
            let req = Request::post("/api/logout")
                .header("host", "rewritten")
                .header("origin", origin)
                .body(Body::empty())
                .unwrap();
            let status = app.clone().oneshot(req).await.unwrap().status();
            assert_eq!(status != StatusCode::FORBIDDEN, ok, "{origin}: {status}");
        }
        // With TRIB_BASE_URL set, it stays the only trusted origin.
        let set = Config::from_lookup(|k| match k {
            "TRIB_BIND" => Some("0.0.0.0:8123".into()),
            "TRIB_BASE_URL" => Some("https://wiki.example.com".into()),
            _ => None,
        })
        .unwrap();
        assert!(serve_mode(&set).local_origins.is_empty());
    }

    #[test]
    fn no_login_makes_the_owner_once_and_refuses_a_team() {
        let db = Db::open_in_memory().unwrap();
        check_no_login(&db).unwrap();
        check_no_login(&db).unwrap();
        let (names, events) = run_write(&db, |tx, _| {
            let owner = crate::domain::users::owner(tx)?;
            Ok((
                (
                    owner.username,
                    owner.display_name,
                    owner.is_site_admin,
                    owner.must_change_password,
                ),
                tx.audit_events(10)?,
            ))
        })
        .unwrap();
        assert_eq!(names, ("owner".into(), "Owner".into(), true, false));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event.action, "user.created");
        assert_eq!(events[0].event.actor_via.as_deref(), Some("cli"));

        create_user(&db, "bob", "Bob", "a long enough password", false).unwrap();
        let (code, message) = check_no_login(&db).unwrap_err();
        assert_eq!(code, 2);
        assert!(message.contains("2 active users"), "{message}");

        // One active user who is not an admin is nobody to act as.
        let db = Db::open_in_memory().unwrap();
        create_user(&db, "bob", "Bob", "a long enough password", false).unwrap();
        assert_eq!(check_no_login(&db).unwrap_err().0, 2);
    }

    #[test]
    fn no_login_warns_only_off_loopback_and_flags_the_environment() {
        let cfg = |bind: &str, on: &str| {
            let (bind, on) = (bind.to_string(), on.to_string());
            Config::from_lookup(move |k| match k {
                "TRIB_BIND" => Some(bind.clone()),
                "TRIB_NO_LOGIN" => Some(on.clone()),
                _ => None,
            })
            .unwrap()
        };
        assert!(no_login_warning(&cfg("0.0.0.0:8080", "1")).is_some());
        assert!(no_login_warning(&cfg("192.168.1.5:8080", "1")).is_some());
        assert!(no_login_warning(&cfg("127.0.0.1:8080", "1")).is_none());
        assert!(no_login_warning(&cfg("0.0.0.0:8080", "0")).is_none());
        assert!(plain_http_warning(&cfg("0.0.0.0:8080", "1")).is_none());
    }

    #[test]
    fn mcp_parses_and_acts_as_the_owner_or_the_named_active_user() {
        assert_eq!(
            parse_command(["trib", "mcp"]),
            Ok(Command::Mcp { user: None })
        );
        assert_eq!(
            parse_command(["trib", "mcp", "--user", "bob"]),
            Ok(Command::Mcp {
                user: Some("bob".into())
            })
        );
        assert_eq!(parse_command(["trib", "mcp", "--user"]), Err(()));
        assert_eq!(
            parse_command(["trib", "mcp", "--help"]),
            Ok(Command::Help(MCP_USAGE))
        );

        let db = Db::open_in_memory().unwrap();
        let owner = stdio_user(&db, None).unwrap();
        assert_eq!(stdio_user(&db, Some("owner")).unwrap(), owner);
        assert_eq!(stdio_user(&db, Some("nobody")).unwrap_err().0, 2);
        create_user(&db, "bob", "Bob", "a long enough password", false).unwrap();
        assert_ne!(stdio_user(&db, Some("bob")).unwrap(), owner);
        // Several users are fine here: the agent is on this machine.
        assert_eq!(stdio_user(&db, None).unwrap(), owner);
        deactivate_user(&db, "bob").unwrap();
        assert_eq!(stdio_user(&db, Some("bob")).unwrap_err().0, 2);
    }
}
