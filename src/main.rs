use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use clap::{Parser, Subcommand};
use dirs::config_dir;

use tokio::io::AsyncWriteExt;

use xs::nu;
use xs::store::{
    parse_ttl, validate_topic, validate_topic_query, FollowOption, Fsync, ReadOptions, Store,
    StoreError, StoreOptions,
};

fn parse_topic(s: &str) -> Result<String, String> {
    validate_topic(s).map_err(|e| e.to_string())?;
    Ok(s.to_string())
}

fn parse_topic_query(s: &str) -> Result<String, String> {
    validate_topic_query(s).map_err(|e| e.to_string())?;
    Ok(s.to_string())
}

#[derive(Parser, Debug)]
#[clap(version)]
struct Args {
    #[clap(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Provides an API to interact with a local store
    Serve(CommandServe),
    /// `cat` the event stream
    Cat(CommandCat),
    /// Append an event to the stream
    Append(CommandAppend),
    /// Retrieve content from Content-Addressable Storage
    Cas(CommandCas),
    /// Store content in Content-Addressable Storage
    CasPost(CommandCasPost),
    /// Remove an item from the stream
    Remove(CommandRemove),
    /// Get the most recent frame for a topic
    Last(CommandLast),
    /// Get a frame by ID
    Get(CommandGet),
    /// Import a frame directly into the store
    Import(CommandImport),
    /// Get the version of the server
    Version(CommandVersion),
    /// Manage the embedded xs.nu module
    Nu(CommandNu),
    /// Generate and manipulate SCRU128 IDs
    Scru128(CommandScru128),
    /// Evaluate a Nushell script with store helper commands available
    Eval(CommandEval),
}

#[derive(Parser, Debug)]
struct CommandServe {
    /// Path to the store
    #[clap(value_parser)]
    path: PathBuf,

    /// Exposes the API on an additional address.
    /// Can be [HOST]:PORT for TCP or <PATH> for Unix domain socket
    #[clap(long, value_parser, value_name = "LISTEN_ADDR")]
    expose: Option<String>,

    /// When to fsync the journal: always (after every append),
    /// interval:<ms> (on a timer, only if something was written), or never
    #[clap(long, value_parser, value_name = "POLICY", default_value_t = Fsync::default())]
    fsync: Fsync,

    /// How often to sweep expired time: frames from disk, in milliseconds.
    /// 0 disables the sweeper
    #[clap(long, value_parser, value_name = "MS", default_value_t = 1000)]
    ttl_sweep: u64,

    /// Load a Nushell plugin binary (nu_plugin_*), making its commands
    /// available to eval and to actors, services and actions. Repeatable
    #[clap(long = "plugin", value_parser, value_name = "PATH")]
    plugins: Vec<PathBuf>,
}

#[derive(Parser, Debug)]
struct CommandCat {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// Follow the stream for new data
    #[clap(long, short = 'f')]
    follow: bool,

    /// Specifies the interval (in milliseconds) to receive a synthetic "xs.pulse" event
    #[clap(long, short = 'p')]
    pulse: Option<u64>,

    /// Skip existing events, only show new ones
    #[clap(long, short = 'n')]
    new: bool,

    /// Start after a specific frame ID (exclusive)
    #[clap(long, short = 'a')]
    after: Option<String>,

    /// Start from a specific frame ID (inclusive)
    #[clap(long)]
    from: Option<String>,

    /// Limit the number of events
    #[clap(long)]
    limit: Option<u64>,

    /// Return the last N events (most recent)
    #[clap(long)]
    last: Option<u64>,

    /// Use Server-Sent Events format
    #[clap(long)]
    sse: bool,

    /// Filter by topic pattern(s): exact, wildcard like user.*, or a
    /// comma-separated list of patterns (user.*,system.start)
    #[clap(long = "topic", short = 'T', value_parser = parse_topic_query)]
    topic: Option<String>,

    /// Include timestamp extracted from frame ID
    #[clap(long)]
    with_timestamp: bool,
}

#[derive(Parser, Debug)]
struct CommandAppend {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// Topic to append to
    #[clap(value_parser = parse_topic)]
    topic: String,

    /// JSON metadata to include with the append
    #[clap(long, value_parser)]
    meta: Option<String>,

    /// Time-to-live for the event. Allowed values: forever, ephemeral, time:<milliseconds>, last:<n>
    #[clap(long)]
    ttl: Option<String>,

    /// Include timestamp extracted from frame ID
    #[clap(long)]
    with_timestamp: bool,
}

#[derive(Parser, Debug)]
struct CommandCas {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// Hash of the content to retrieve
    #[clap(value_parser)]
    hash: String,
}

#[derive(Parser, Debug)]
struct CommandCasPost {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,
}

#[derive(Parser, Debug)]
struct CommandRemove {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// ID of the item to remove
    #[clap(value_parser)]
    id: String,
}

#[derive(Parser, Debug)]
struct CommandLast {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// [topic] [count] - topic to filter by and/or number of frames to return
    #[clap(value_parser)]
    args: Vec<String>,

    /// Follow for updates to the most recent frame
    #[clap(long, short = 'f')]
    follow: bool,

    /// Include timestamp extracted from frame ID
    #[clap(long)]
    with_timestamp: bool,
}

impl CommandLast {
    fn parse_args(&self) -> Result<(Option<String>, usize), xs::Error> {
        let mut topic: Option<String> = None;
        let mut count: usize = 1;

        for arg in &self.args {
            if let Ok(n) = arg.parse::<usize>() {
                count = n;
            } else {
                validate_topic_query(arg)?;
                topic = Some(arg.clone());
            }
        }

        Ok((topic, count))
    }
}

#[derive(Parser, Debug)]
struct CommandGet {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// ID of the frame to get
    #[clap(value_parser)]
    id: String,

    /// Include timestamp extracted from frame ID
    #[clap(long)]
    with_timestamp: bool,
}

#[derive(Parser, Debug)]
struct CommandEval {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,

    /// Script file to evaluate, or "-" to read from stdin
    #[clap(value_parser)]
    file: Option<String>,

    /// Evaluate script from command line
    #[clap(short = 'c', long = "commands")]
    commands: Option<String>,
}

fn extract_addr_from_command(command: &Command) -> Option<String> {
    match command {
        Command::Cat(cmd) => Some(cmd.addr.clone()),
        Command::Append(cmd) => Some(cmd.addr.clone()),
        Command::Cas(cmd) => Some(cmd.addr.clone()),
        Command::CasPost(cmd) => Some(cmd.addr.clone()),
        Command::Remove(cmd) => Some(cmd.addr.clone()),
        Command::Last(cmd) => Some(cmd.addr.clone()),
        Command::Get(cmd) => Some(cmd.addr.clone()),
        Command::Import(cmd) => Some(cmd.addr.clone()),
        Command::Version(cmd) => Some(cmd.addr.clone()),
        Command::Eval(cmd) => Some(cmd.addr.clone()),
        Command::Serve(_) | Command::Nu(_) | Command::Scru128(_) => None,
    }
}

fn format_connection_error(addr: &str) -> String {
    format!("no store at: {addr}\nto start one:\n  xs serve {addr}")
}

#[tokio::main]
async fn main() -> Result<(), xs::Error> {
    // Install the default rustls crypto provider first
    #[allow(deprecated, reason = "Nushell's own TLS still uses ring")]
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    nu_command::tls::CRYPTO_PROVIDER
        .default()
        .then_some(())
        .expect("failed to set nu_command crypto provider");

    let args = Args::parse();
    let addr = extract_addr_from_command(&args.command);
    let res = match args.command {
        Command::Serve(args) => serve(args).await,
        Command::Cat(args) => cat(args).await,
        Command::Append(args) => append(args).await,
        Command::Cas(args) => cas(args).await,
        Command::CasPost(args) => cas_post(args).await,
        Command::Remove(args) => remove(args).await,
        Command::Last(args) => last(args).await,
        Command::Get(args) => get(args).await,
        Command::Import(args) => import(args).await,
        Command::Version(args) => version(args).await,
        Command::Eval(args) => eval(args).await,
        Command::Nu(args) => run_nu(args),
        Command::Scru128(args) => run_scru128(args),
    };
    if let Err(err) = res {
        // Check if it's a NotFound error - exit silently with status 1
        if xs::error::NotFound::is_not_found(&err) {
            std::process::exit(1);
        }
        // Check if it's a file not found error (connection failure)
        else if xs::error::has_not_found_io_error(&err) {
            if let Some(addr) = addr {
                eprintln!("{}", format_connection_error(&addr));
            } else {
                eprintln!("command error: {err}");
            }
            std::process::exit(1);
        }
        // All other errors
        else {
            eprintln!("command error: {err}");
            std::process::exit(1);
        }
    }
    Ok(())
}

async fn serve(args: CommandServe) -> Result<(), xs::Error> {
    xs::trace::init();

    tracing::trace!("Starting server with path: {:?}", args.path);

    let options = StoreOptions::builder()
        .fsync(args.fsync)
        .ttl_sweep(Duration::from_millis(args.ttl_sweep))
        .build();
    let store = match Store::open(args.path.clone(), options) {
        Ok(store) => store,
        Err(StoreError::Locked) => {
            let sock_path = args.path.join("sock");
            eprintln!("store locked: {} (already running)", args.path.display());
            eprintln!("connect to it:");
            eprintln!(
                "  curl --unix-socket {} http://localhost/",
                sock_path.display()
            );
            eprintln!("or with xs.nu:");
            eprintln!(
                "  with-env {{XS_ADDR: \"{}\"}} {{ .cat }}",
                sock_path.display()
            );
            std::process::exit(1);
        }
        Err(e) => return Err(e.into()),
    };
    let mut engine = nu::Engine::new()?;
    let store = if args.plugins.is_empty() {
        store
    } else {
        engine.add_plugins(&args.plugins)?;
        store.with_base_engine(engine.state.clone())
    };

    {
        let store = store.clone();
        tokio::spawn(async move {
            let _ = xs::trace::log_stream(store).await;
        });
    }

    {
        let store = store.clone();
        tokio::spawn(async move {
            if let Err(e) = xs::processor::actor::run(store).await {
                eprintln!("Actor processor error: {e}");
            }
        });
    }

    let service_handle = {
        let store = store.clone();
        tokio::spawn(async move {
            if let Err(e) = xs::processor::service::run(store).await {
                eprintln!("Service processor error: {e}");
            }
        })
    };

    {
        let store = store.clone();
        tokio::spawn(async move {
            if let Err(e) = xs::processor::action::run(store).await {
                eprintln!("Action processor error: {e}");
            }
        });
    }

    tokio::select! {
        res = xs::api::serve(store.clone(), engine.clone(), args.expose) => { res?; }
        _ = shutdown_signal() => {}
    }

    store.append(xs::store::Frame::builder("xs.stopping").build())?;
    let _ = tokio::time::timeout(Duration::from_secs(3), service_handle).await;
    store.flush()?;

    Ok(())
}

// Both SIGINT and SIGTERM must run the xs.stopping protocol: supervisors send
// SIGTERM, and without the protocol service-spawned children leak.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm =
            signal(SignalKind::terminate()).expect("failed to install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
    }
    // Windows has no SIGTERM. ctrl_close fires when the console window is
    // closed (a supervisor gets ~5s before Windows force-kills), ctrl_shutdown
    // fires on system shutdown/logoff -- both are the closest analogs to
    // "asked to terminate, clean up first". ctrl_close only reaches console
    // processes, not services stopped via SERVICE_CONTROL_STOP, so this is
    // best-effort console coverage, not full service support.
    #[cfg(windows)]
    {
        use tokio::signal::windows::{ctrl_close, ctrl_shutdown};
        let mut close = ctrl_close().expect("failed to install CTRL_CLOSE handler");
        let mut shutdown = ctrl_shutdown().expect("failed to install CTRL_SHUTDOWN handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = close.recv() => {}
            _ = shutdown.recv() => {}
        }
    }
}

/// Upper bound on bytes `cat` coalesces into a single stdout write.
const CAT_WRITE_BUF: usize = 256 * 1024;

/// Fill `buf` with `first` plus every chunk already waiting in `receiver`,
/// up to `CAT_WRITE_BUF`. Never waits, so a follower still sees each frame as
/// soon as it arrives; a backlog is written in one go instead of per frame.
/// Returns the error the read ended with, if it is among what was ready.
fn drain_ready(
    first: bytes::Bytes,
    receiver: &mut tokio::sync::mpsc::Receiver<Result<bytes::Bytes, xs::Error>>,
    buf: &mut Vec<u8>,
) -> Option<xs::Error> {
    buf.clear();
    buf.extend_from_slice(&first);
    while buf.len() < CAT_WRITE_BUF {
        match receiver.try_recv() {
            Ok(Ok(more)) => buf.extend_from_slice(&more),
            Ok(Err(err)) => return Some(err),
            Err(_) => break,
        }
    }
    None
}

/// Writes what the read sends to stdout until it ends, with no watch on
/// stdout. Returns the error the read ended with, if it ended early.
async fn copy_out(
    receiver: &mut tokio::sync::mpsc::Receiver<Result<bytes::Bytes, xs::Error>>,
    stdout: &mut tokio::io::Stdout,
) -> std::io::Result<Option<xs::Error>> {
    let mut buf = Vec::with_capacity(CAT_WRITE_BUF);
    while let Some(item) = receiver.recv().await {
        let bytes = match item {
            Ok(bytes) => bytes,
            Err(err) => return Ok(Some(err)),
        };
        let ended = drain_ready(bytes, receiver, &mut buf);
        stdout.write_all(&buf).await?;
        stdout.flush().await?;
        if ended.is_some() {
            return Ok(ended);
        }
    }
    Ok(None)
}

async fn cat(args: CommandCat) -> Result<(), xs::Error> {
    let after = if let Some(after) = &args.after {
        match scru128::Scru128Id::from_str(after) {
            Ok(id) => Some(id),
            Err(_) => return Err(format!("Invalid after: {after}").into()),
        }
    } else {
        None
    };
    let from = if let Some(from) = &args.from {
        match scru128::Scru128Id::from_str(from) {
            Ok(id) => Some(id),
            Err(_) => return Err(format!("Invalid from: {from}").into()),
        }
    } else {
        None
    };
    let options = ReadOptions::builder()
        .new(args.new)
        .follow(if let Some(pulse) = args.pulse {
            FollowOption::WithHeartbeat(Duration::from_millis(pulse))
        } else if args.follow {
            FollowOption::On
        } else {
            FollowOption::Off
        })
        .maybe_after(after)
        .maybe_from(from)
        .maybe_limit(args.limit.map(|l| l as usize))
        .maybe_last(args.last.map(|l| l as usize))
        .maybe_topic(args.topic.clone())
        .build();
    let mut receiver = xs::client::cat(&args.addr, options, args.sse, args.with_timestamp).await?;
    let mut stdout = tokio::io::stdout();
    // The error the read ended with, if it ended early (ADR 0008).
    let mut ended = None;

    // On unix, watch stdout so a closed pipe ends a quiet follow at once
    // (`xs cat -f | head -1`). Only what a reader can close is watched: a
    // pipe, a socket, a terminal. A regular file or /dev/null never closes,
    // and the kernel refuses to watch one (EPERM from Linux's epoll, EINVAL
    // from macOS's kqueue), so those get the plain write loop.
    #[cfg(unix)]
    let watch = {
        use nix::unistd::dup;
        use std::io::IsTerminal;
        use std::os::unix::fs::FileTypeExt;
        use std::os::unix::io::AsFd;
        use tokio::io::unix::AsyncFd;

        let stdout_file = std::fs::File::from(dup(std::io::stdout().as_fd())?);
        let kind = stdout_file.metadata()?.file_type();
        if kind.is_fifo() || kind.is_socket() || stdout_file.is_terminal() {
            Some(AsyncFd::new(stdout_file)?)
        } else {
            None
        }
    };

    #[cfg(unix)]
    let result = match watch {
        Some(async_fd) => {
            use std::io::Write;

            async {
                let mut buf = Vec::with_capacity(CAT_WRITE_BUF);
                loop {
                    tokio::select! {
                        biased;

                        item = receiver.recv() => {
                            match item {
                                Some(Ok(bytes)) => {
                                    ended = drain_ready(bytes, &mut receiver, &mut buf);
                                    if let Err(e) = stdout.write_all(&buf).await {
                                        if e.kind() == std::io::ErrorKind::BrokenPipe {
                                            break;
                                        }
                                        return Err(e);
                                    }
                                    stdout.flush().await?;
                                    if ended.is_some() {
                                        break;
                                    }
                                }
                                Some(Err(err)) => {
                                    ended = Some(err);
                                    break;
                                }
                                None => break,
                            }
                        },

                        Ok(mut guard) = async_fd.writable() => {
                            // On Linux, after the read end of a pipe closes, the kernel keeps EPOLLOUT
                            // set together with ERR/HUP, so AsyncFd wakes immediately and will re-poll
                            // unless all readiness bits are cleared.
                            let ready = guard.ready();

                            // Tokio exposes "write closed" (EPOLLHUP/ERR) via is_write_closed().
                            // If set, the output is definitely gone and we should exit.
                            if ready.is_write_closed() {
                                break;
                            }

                            // Platform differences:
                            //   - macOS/BSD: a zero-length write to a closed pipe returns EPIPE.
                            //   - Linux: a zero-length write to a closed pipe just returns 0 (no error).
                            // Check both: treat either a closed write side or EPIPE as termination.
                            match guard.try_io(|inner| inner.get_ref().write(&[])) {
                                Ok(Err(e)) if e.kind() == std::io::ErrorKind::BrokenPipe => break,
                                Ok(Err(e)) => return Err(e), // genuine error
                                _ => {} // success or WouldBlock
                            }

                            // Always clear exactly the bits we observed: Linux will keep signaling
                            // WRITABLE together with HUP/ERR, and not clearing all of them causes a
                            // spin loop.
                            guard.clear_ready_matching(ready);
                        }
                    }
                }
                Ok::<_, std::io::Error>(())
            }
            .await
        }
        None => copy_out(&mut receiver, &mut stdout)
            .await
            .map(|e| ended = e),
    };

    #[cfg(not(unix))]
    let result = copy_out(&mut receiver, &mut stdout)
        .await
        .map(|e| ended = e);

    match result {
        Ok(_) => match ended {
            Some(err) => Err(err),
            None => Ok(()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e.into()),
    }
}

use std::io::IsTerminal;
use tokio::io::stdin;
use tokio::io::AsyncRead;

/// Writes a one-shot command's response to stdout and flushes it. Tokio's
/// stdout only queues a write for its blocking pool; without the flush, `main`
/// can return first, and the runtime's shutdown drops the write while it is
/// still queued, so the command prints nothing (`xs append` on a loaded macOS
/// runner, in CI for #178).
async fn print_out(response: &[u8]) -> Result<(), xs::Error> {
    let mut stdout = tokio::io::stdout();
    stdout.write_all(response).await?;
    stdout.flush().await?;
    Ok(())
}

async fn append(args: CommandAppend) -> Result<(), xs::Error> {
    let meta = args
        .meta
        .as_ref()
        .map(|meta_str| serde_json::from_str(meta_str))
        .transpose()?;

    let ttl = match args.ttl {
        Some(ref ttl_str) => Some(parse_ttl(ttl_str)?),
        None => None,
    };

    let input: Box<dyn AsyncRead + Unpin + Send> = if !std::io::stdin().is_terminal() {
        // Stdin is a pipe, use it as input
        Box::new(stdin())
    } else {
        // Stdin is not a pipe, use an empty reader
        Box::new(tokio::io::empty())
    };

    let response = xs::client::append(
        &args.addr,
        &args.topic,
        input,
        meta.as_ref(),
        ttl,
        args.with_timestamp,
    )
    .await?;

    print_out(&response).await?;
    Ok(())
}

async fn cas(args: CommandCas) -> Result<(), xs::Error> {
    let integrity = ssri::Integrity::from_str(&args.hash)?;
    let mut stdout = tokio::io::stdout();
    xs::client::cas_get(&args.addr, integrity, &mut stdout).await?;
    stdout.flush().await?;
    Ok(())
}

async fn cas_post(args: CommandCasPost) -> Result<(), xs::Error> {
    let input: Box<dyn AsyncRead + Unpin + Send> = if !std::io::stdin().is_terminal() {
        Box::new(stdin())
    } else {
        Box::new(tokio::io::empty())
    };

    let response = xs::client::cas_post(&args.addr, input).await?;
    print_out(&response).await?;
    Ok(())
}

async fn remove(args: CommandRemove) -> Result<(), xs::Error> {
    xs::client::remove(&args.addr, &args.id).await?;
    Ok(())
}

async fn last(args: CommandLast) -> Result<(), xs::Error> {
    let (topic, count) = args.parse_args()?;
    xs::client::last(
        &args.addr,
        topic.as_deref(),
        count,
        args.follow,
        args.with_timestamp,
    )
    .await
}

async fn get(args: CommandGet) -> Result<(), xs::Error> {
    let response = xs::client::get(&args.addr, &args.id, args.with_timestamp).await?;
    print_out(&response).await?;
    Ok(())
}

#[derive(Parser, Debug)]
struct CommandImport {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,
}

async fn import(args: CommandImport) -> Result<(), xs::Error> {
    let input: Box<dyn AsyncRead + Unpin + Send> = if !std::io::stdin().is_terminal() {
        Box::new(stdin())
    } else {
        Box::new(tokio::io::empty())
    };

    let response = xs::client::import(&args.addr, input).await?;
    print_out(&response).await?;
    Ok(())
}

#[derive(Parser, Debug)]
struct CommandVersion {
    /// Address to connect to [HOST]:PORT or <PATH> for Unix domain socket
    #[clap(value_parser)]
    addr: String,
}

async fn version(args: CommandVersion) -> Result<(), xs::Error> {
    let response = xs::client::version(&args.addr).await?;
    println!("{}", String::from_utf8_lossy(&response));
    Ok(())
}

async fn eval(args: CommandEval) -> Result<(), xs::Error> {
    use tokio::io::{stdin, AsyncReadExt};

    // Read script content
    let script = match (&args.file, &args.commands) {
        (Some(_), Some(_)) => {
            eprintln!("error: cannot specify both file and -c");
            std::process::exit(1);
        }
        (None, None) => {
            eprintln!("error: provide a script file or use -c");
            std::process::exit(1);
        }
        (Some(path), None) if path == "-" => {
            let mut script_content = String::new();
            stdin().read_to_string(&mut script_content).await?;
            script_content
        }
        (Some(path), None) => match tokio::fs::read_to_string(path).await {
            Ok(content) => content,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("file not found: \"{path}\"");
                eprintln!("to run an inline script, use -c:");
                eprintln!("  xs eval {} -c \"{}\"", args.addr, path);
                std::process::exit(1);
            }
            Err(e) => return Err(e.into()),
        },
        (None, Some(cmd)) => cmd.clone(),
    };

    // Call the client eval function (streams directly to stdout)
    xs::client::eval(&args.addr, script).await?;
    Ok(())
}

#[derive(Parser, Debug)]
struct CommandNu {
    /// Install xs.nu into your Nushell config
    #[clap(long)]
    install: bool,
    /// Remove previously installed xs.nu files
    #[clap(long)]
    clean: bool,
    /// Explicit path for xs.nu library file (requires --install)
    #[clap(long, value_parser)]
    lib_path: Option<PathBuf>,
    /// Explicit path for xs-use.nu autoload stub (requires --install)
    #[clap(long, value_parser)]
    autoload_path: Option<PathBuf>,
}

#[derive(Parser, Debug)]
struct CommandScru128 {
    #[clap(subcommand)]
    command: Option<Scru128Command>,
}

#[derive(Subcommand, Debug)]
enum Scru128Command {
    /// Unpack a SCRU128 ID into its component fields
    Unpack {
        /// SCRU128 ID string, or "-" to read from stdin
        id: String,
    },
    /// Pack component fields into a SCRU128 ID (reads JSON from stdin)
    Pack,
}

const XS_NU: &str = include_str!("../xs.nu");

fn lib_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(conf) = config_dir() {
        dirs.push(conf.join("nushell").join("scripts"));
    }
    if let Ok(extra) = std::env::var("NU_LIB_DIRS") {
        dirs.extend(std::env::split_paths(&extra));
    }
    dirs
}

fn autoload_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(conf) = config_dir() {
        dirs.push(conf.join("nushell").join("vendor").join("autoload"));
    }
    dirs.extend(nu_vendor_autoload_dirs());
    dirs
}

fn nu_vendor_autoload_dirs() -> Vec<PathBuf> {
    let output = std::process::Command::new("nu")
        .args(["-n", "-c", "$nu.vendor-autoload-dirs | to json"])
        .output();
    if let Ok(out) = output {
        if out.status.success() {
            if let Ok(list) = serde_json::from_slice::<Vec<String>>(&out.stdout) {
                return list.into_iter().map(PathBuf::from).collect();
            }
        }
    }
    Vec::new()
}

fn ask(prompt: &str) -> bool {
    eprint!("{prompt}");
    let mut input = String::new();
    let _ = std::io::stdin().read_line(&mut input);
    matches!(input.trim(), "y" | "Y")
}

fn test_write(path: &Path) -> bool {
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return false;
        }
    }
    let tmp = path.with_extension("tmp");
    match std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&tmp);
            true
        }
        Err(_) => false,
    }
}

fn find_paths() -> Result<(PathBuf, PathBuf), String> {
    let mut xs_path = None;
    let mut stub_path = None;

    let lib_candidates: Vec<PathBuf> = {
        let mut v = Vec::new();
        if let Some(conf) = config_dir() {
            v.push(conf.join("nushell").join("scripts").join("xs.nu"));
        }
        if let Ok(extra) = std::env::var("NU_LIB_DIRS") {
            for dir in std::env::split_paths(&extra) {
                let candidate = if dir.ends_with("scripts") {
                    dir.join("xs.nu")
                } else {
                    dir.join("scripts").join("xs.nu")
                };
                v.push(candidate);
            }
        }
        v
    };

    for cand in lib_candidates {
        if test_write(&cand) {
            xs_path = Some(cand);
            break;
        }
    }

    let auto_candidates: Vec<PathBuf> = {
        let mut v = Vec::new();
        for dir in nu_vendor_autoload_dirs() {
            v.push(dir.join("xs-use.nu"));
        }
        v
    };

    for cand in auto_candidates {
        if test_write(&cand) {
            stub_path = Some(cand);
            break;
        }
    }

    match (xs_path, stub_path) {
        (Some(xs), Some(stub)) => Ok((xs, stub)),
        _ => Err("Could not find writable install locations".into()),
    }
}

fn install(lib_path: Option<PathBuf>, autoload_path: Option<PathBuf>) -> Result<(), xs::Error> {
    // Use explicit paths if provided, otherwise discover them
    let (xs_path, stub_path) = match (lib_path, autoload_path) {
        (Some(lib), Some(auto)) => (lib, auto),
        (None, None) => find_paths().map_err(std::io::Error::other)?,
        _ => {
            return Err("Both --lib-path and --autoload-path must be provided together".into());
        }
    };

    let targets = vec![xs_path.clone(), stub_path.clone()];
    println!("will install:");
    for t in &targets {
        if t.exists() {
            println!("  {} (overwrite)", t.display());
        } else {
            println!("  {}", t.display());
        }
    }
    if !ask("Proceed? (y/N) ") {
        println!("aborted");
        return Ok(());
    }

    std::fs::create_dir_all(xs_path.parent().unwrap())?;
    std::fs::write(&xs_path, XS_NU)?;
    println!("installed {}", xs_path.display());

    let stub_content =
        "# Autogenerated by `xs nu --install`\n# Load xs's commands every session\nuse xs.nu *\n";
    std::fs::create_dir_all(stub_path.parent().unwrap())?;
    std::fs::write(&stub_path, stub_content)?;
    println!("installed {}", stub_path.display());

    Ok(())
}

fn clean() -> Result<(), xs::Error> {
    use std::collections::BTreeSet;

    let mut targets = BTreeSet::new();
    for dir in lib_dirs() {
        let p = dir.join("xs.nu");
        if p.exists() {
            targets.insert(p);
        }
    }
    for dir in autoload_dirs() {
        let p = dir.join("xs-use.nu");
        if p.exists() {
            targets.insert(p);
        }
    }

    if targets.is_empty() {
        println!("no installed files found");
        return Ok(());
    }

    println!("will remove:");
    for t in &targets {
        println!("  {}", t.display());
    }
    if !ask("Proceed? (y/N) ") {
        println!("aborted");
        return Ok(());
    }

    for t in &targets {
        std::fs::remove_file(t)?;
        println!("removed {}", t.display());
    }
    Ok(())
}

fn run_nu(cmd: CommandNu) -> Result<(), xs::Error> {
    if cmd.clean {
        clean()
    } else if cmd.install {
        install(cmd.lib_path, cmd.autoload_path)
    } else {
        print!("{XS_NU}");
        Ok(())
    }
}

fn run_scru128(cmd: CommandScru128) -> Result<(), xs::Error> {
    match cmd.command {
        Some(Scru128Command::Unpack { id }) => {
            let result = xs::scru128::unpack(&id)?;
            println!("{result}");
        }
        Some(Scru128Command::Pack) => {
            let result = xs::scru128::pack()?;
            println!("{result}");
        }
        None => {
            let result = xs::scru128::generate()?;
            println!("{result}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{drain_ready, CAT_WRITE_BUF};

    use bytes::Bytes;
    use tokio::sync::mpsc;

    /// A channel already holding `chunks`, so `try_recv` yields them without
    /// waiting, as it would for a `cat` with a backlog.
    fn queued(chunks: &[&[u8]]) -> mpsc::Receiver<Result<Bytes, xs::Error>> {
        let (tx, rx) = mpsc::channel(16);
        for chunk in chunks {
            tx.try_send(Ok(Bytes::copy_from_slice(chunk))).unwrap();
        }
        rx
    }

    /// One chunk waiting means one chunk written. This is what keeps a
    /// `--follow` responsive: the drain never waits for company.
    #[test]
    fn one_chunk_is_written_alone() {
        let mut rx = queued(&[]);
        let mut buf = Vec::new();
        drain_ready(Bytes::from_static(b"a\n"), &mut rx, &mut buf);
        assert_eq!(buf, b"a\n");
    }

    /// A backlog is coalesced, in the order it arrived. The whole point of
    /// batching is that this becomes one write instead of four.
    #[test]
    fn a_backlog_coalesces_in_order() {
        let mut rx = queued(&[b"b\n", b"c\n", b"d\n"]);
        let mut buf = Vec::new();
        drain_ready(Bytes::from_static(b"a\n"), &mut rx, &mut buf);
        assert_eq!(buf, b"a\nb\nc\nd\n");
    }

    /// The buffer is reused across writes, so each one has to start empty.
    /// Without the clear, every write repeats everything before it.
    #[test]
    fn the_buffer_does_not_carry_over_between_writes() {
        let mut rx = queued(&[b"b\n"]);
        let mut buf = Vec::new();
        drain_ready(Bytes::from_static(b"a\n"), &mut rx, &mut buf);
        assert_eq!(buf, b"a\nb\n");

        drain_ready(Bytes::from_static(b"c\n"), &mut rx, &mut buf);
        assert_eq!(buf, b"c\n", "the second write repeated the first");
    }

    /// `CAT_WRITE_BUF` says when to stop asking for more, not how much may be
    /// written. A chunk is a whole frame, so the one the drain starts from
    /// goes out entire even when it is bigger than the cap on its own.
    #[test]
    fn a_first_chunk_larger_than_the_cap_is_not_split() {
        let big = vec![b'x'; CAT_WRITE_BUF * 2];
        let mut rx = queued(&[]);
        let mut buf = Vec::new();
        drain_ready(Bytes::from(big.clone()), &mut rx, &mut buf);
        assert_eq!(buf.len(), big.len());
    }

    /// The same for a chunk taken off the queue: the cap is checked before
    /// asking for another, never applied to one already taken, so no write
    /// ends mid-frame.
    #[test]
    fn a_queued_chunk_crossing_the_cap_is_not_truncated() {
        let mut rx = queued(&[b"tail\n"]);
        let mut buf = Vec::new();
        // One byte under the cap, so the loop runs once more and the chunk it
        // takes has nowhere to fit.
        drain_ready(
            Bytes::from(vec![b'x'; CAT_WRITE_BUF - 1]),
            &mut rx,
            &mut buf,
        );
        assert_eq!(
            buf.len(),
            CAT_WRITE_BUF - 1 + 5,
            "the queued chunk was cut to fit the cap"
        );
        assert!(buf.ends_with(b"tail\n"));
    }

    /// Once the buffer is at the cap the drain stops asking, so a queued chunk
    /// waits for the next write rather than joining this one.
    #[test]
    fn the_cap_stops_the_drain_asking_for_more() {
        let mut rx = queued(&[b"next\n"]);
        let mut buf = Vec::new();
        drain_ready(Bytes::from(vec![b'x'; CAT_WRITE_BUF]), &mut rx, &mut buf);
        assert_eq!(buf.len(), CAT_WRITE_BUF, "it took a chunk past the cap");

        drain_ready(Bytes::from_static(b"last\n"), &mut rx, &mut buf);
        assert_eq!(buf, b"last\nnext\n", "the held-back chunk never arrived");
    }
}
