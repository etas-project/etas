//! One read-only scheduler snapshot per local Unix socket connection.
use crate::{error::CliError, exit::CliExit};
use etas_interpreter::api::RunControl;
use std::{
    fs,
    io::{self, Write},
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

const QUERY_TIMEOUT: Duration = Duration::from_secs(3);

fn endpoint(pid: u32, create: bool) -> io::Result<PathBuf> {
    // A fixed rendezvous directory lets a shell attach across TMPDIR settings.
    let uid = unsafe { libc::geteuid() };
    let dir = Path::new("/tmp").join(format!("etas-debug-{uid}"));
    if create {
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            result => result?,
        }
    }
    let metadata = fs::symlink_metadata(&dir)?;
    if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} must be a private directory owned by the current user",
                dir.display()
            ),
        ));
    }
    Ok(dir.join(format!("{pid}.sock")))
}

pub(super) fn query(pid: u32, stdout: &mut dyn Write) -> Result<CliExit, CliError> {
    let stream = endpoint(pid, false)
        .and_then(UnixStream::connect)
        .map_err(|e| CliError::RuntimeState(format!("cannot attach to Etas PID {pid}: {e}")))?;
    stream
        .set_read_timeout(Some(QUERY_TIMEOUT + Duration::from_secs(1)))
        .map_err(|e| CliError::RuntimeState(e.to_string()))?;
    let document: serde_json::Value =
        serde_json::from_reader(io::BufReader::new(stream)).map_err(|e| {
            CliError::RuntimeState(format!("incomplete debug reply from PID {pid}: {e}"))
        })?;
    if let Some(error) = document.get("error").and_then(|value| value.as_str()) {
        return Err(CliError::RuntimeState(format!("Etas PID {pid}: {error}")));
    }
    let mut output =
        serde_json::to_vec_pretty(&document).map_err(|e| CliError::RuntimeState(e.to_string()))?;
    output.push(b'\n');
    stdout.write_all(&output).map_err(|source| CliError::Io {
        path: "<stdout>".into(),
        source,
    })?;
    Ok(CliExit::Success)
}

pub(crate) struct DebugEndpoint {
    path: PathBuf,
    // Dropping the sender wakes accept or an in-flight query.
    _shutdown: tokio::sync::oneshot::Sender<()>,
}

impl DebugEndpoint {
    pub(crate) fn start(control: RunControl) -> io::Result<Self> {
        let path = endpoint(std::process::id(), true)?;
        let listener = match UnixListener::bind(&path) {
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                // A killed run may have left a socket for this recycled PID.
                if !fs::symlink_metadata(&path)?.file_type().is_socket()
                    || !UnixStream::connect(&path)
                        .is_err_and(|e| e.kind() == io::ErrorKind::ConnectionRefused)
                {
                    return Err(error);
                }
                fs::remove_file(&path)?;
                UnixListener::bind(&path)?
            }
            result => result?,
        };
        let (shutdown, stopped) = tokio::sync::oneshot::channel();
        let guard = Self {
            path,
            _shutdown: shutdown,
        };
        listener.set_nonblocking(true)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()?;
        // Keep PID attachment responsive even while the evaluator owns its thread.
        std::thread::Builder::new()
            .name("etas-debug".into())
            .spawn(move || {
                runtime
                    .block_on(async move {
                        let listener = tokio::net::UnixListener::from_std(listener)?;
                        tokio::select! {
                            _ = stopped => Ok::<(), io::Error>(()),
                            result = serve(listener, control) => result,
                        }
                    })
                    .unwrap_or_else(|e| tracing::warn!("live scheduler endpoint closed: {e}"))
            })?;
        Ok(guard)
    }
}

impl Drop for DebugEndpoint {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

async fn serve(listener: tokio::net::UnixListener, control: RunControl) -> io::Result<()> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let reply = match tokio::time::timeout(QUERY_TIMEOUT, control.scheduler_snapshot()).await {
            Ok(Some(snapshot)) => serde_json::to_vec(&snapshot).map_err(io::Error::other)?,
            Ok(None) => br#"{"error":"the invocation has finished"}"#.to_vec(),
            Err(_) => {
                br#"{"error":"scheduler did not reach a safe point within 3 seconds"}"#.to_vec()
            }
        };
        // A slow or detached debugger must not block the coordinator or future attachments.
        let _ = tokio::time::timeout(QUERY_TIMEOUT, stream.write_all(&reply)).await;
    }
}
