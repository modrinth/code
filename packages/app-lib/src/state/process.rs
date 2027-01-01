use crate::ErrorKind;
use crate::State;
use crate::event::emit::{emit_instance, emit_process};
use crate::event::{InstancePayloadType, ProcessPayloadType};
#[cfg(feature = "tauri")]
use crate::event::{LogEvent, LogPayload};
#[cfg(windows)]
use crate::util::blocking_reader::Blocking;
use crate::util::io;
use crate::util::rpc::RpcServer;
use anyhow::Context;
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use dashmap::DashMap;
use modrinth_sandbox::{
    SandboxChild, SandboxEnv, SandboxExitStatus, minecraft::MinecraftCommand,
};
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::Deserialize;
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
#[cfg(unix)]
use tokio::net::unix::pipe::Receiver;
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};
use tracing::info;
use uuid::Uuid;

/// Relative to the instance directory.
const LAUNCHER_LOG_PATH: [&str; 2] = ["logs", "launcher_log.txt"];
const LOG_BUFFER_CAPACITY: usize = 50_000;
const LAUNCH_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(120);
const OUTPUT_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
const LAUNCH_FAILURE_OUTPUT_LINES: usize = 10;

struct LogRingBuffer {
    lines: VecDeque<String>,
}

impl LogRingBuffer {
    fn new() -> Self {
        Self {
            lines: VecDeque::new(),
        }
    }

    fn push(&mut self, line: String) {
        if self.lines.len() >= LOG_BUFFER_CAPACITY {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    fn get_all(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    fn clear(&mut self) {
        self.lines.clear();
    }
}

static LOG_BUFFERS: LazyLock<DashMap<String, LogRingBuffer>> =
    LazyLock::new(DashMap::new);

pub fn push_log_line(instance_id: &str, line: String) {
    LOG_BUFFERS
        .entry(instance_id.to_string())
        .or_insert_with(LogRingBuffer::new)
        .push(line);
}

pub fn get_log_buffer(instance_id: &str) -> Vec<String> {
    LOG_BUFFERS
        .get(instance_id)
        .map(|buf| buf.get_all())
        .unwrap_or_default()
}

pub fn clear_log_buffer(instance_id: &str) {
    if let Some(mut buf) = LOG_BUFFERS.get_mut(instance_id) {
        buf.clear();
    }
}

pub fn remove_log_buffer(instance_id: &str) {
    LOG_BUFFERS.remove(instance_id);
}

/// Starts a new launcher log for the instance.
#[tracing::instrument(level = "trace", skip_all)]
async fn open_log(
    instance_dir: &Path,
    path: &Path,
    instance_path: &str,
) -> Result<File, io::IOError> {
    let header = format!(
        "# Minecraft launcher log started at {}\n# Instance: {instance_path} \n\n\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    );

    io::commit(|_| {
        io::open_no_follow(instance_dir, path, io::OpenMode::Truncate)
            .and_then(|mut file| {
                file.write_all(header.as_bytes())?;
                Ok(file)
            })
            .map_err(|e| io::IOError::with_path(e, instance_dir.join(path)))
    })
    .await
}

async fn persist_process(
    pool: &SqlitePool,
    pid: u32,
    metadata: &ProcessMetadata,
    executable: &str,
    post_exit_command: Option<&str>,
) -> crate::Result<(i64, i64)> {
    let pid = i64::from(pid);
    let start_time = metadata.start_time.timestamp();
    let instance_id = &metadata.instance_id;
    let instance_name = &metadata.instance_name;
    sqlx::query!(
        "
				INSERT INTO processes
					(pid, start_time, name, executable, instance_id,
					 post_exit_command)
				VALUES (?, ?, ?, ?, ?, ?)
				ON CONFLICT(pid) DO UPDATE SET
					start_time = excluded.start_time,
					name = excluded.name,
					executable = excluded.executable,
					instance_id = excluded.instance_id,
					post_exit_command = excluded.post_exit_command
				",
        pid,
        start_time,
        instance_name,
        executable,
        instance_id,
        post_exit_command,
    )
    .execute(pool)
    .await?;
    Ok((pid, start_time))
}

fn transient_wait_error(error: &anyhow::Error) -> bool {
    use std::io::ErrorKind::{Interrupted, WouldBlock};

    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| matches!(e.kind(), Interrupted | WouldBlock))
}

async fn cleanup_failed_launch(
    mut launch: LaunchReservation,
    mut child: SandboxChild,
    pool: SqlitePool,
    persisted_process: Option<(i64, i64)>,
) -> Option<SandboxExitStatus> {
    let status = match child.try_wait() {
        Ok(Some(status)) => Some(status),
        _ => {
            if let Err(error) = child.kill().await {
                tracing::warn!(%error, "Could not stop Minecraft after a failed launch");
            }
            child
                .wait()
                .await
                .inspect_err(|error| {
                    tracing::warn!(%error, "Could not reap Minecraft after a failed launch");
                })
                .ok()
        }
    };
    if status.is_some() {
        clear_persisted_process(&pool, persisted_process).await;
    } else if persisted_process.is_none() {
        // Without a PID there is no independent way to check for exit.
        launch.release_on_drop = false;
    }
    status
}

async fn clear_persisted_process(
    pool: &SqlitePool,
    process: Option<(i64, i64)>,
) {
    let Some((pid, start_time)) = process else {
        return;
    };
    if let Err(error) = sqlx::query!(
        "DELETE FROM processes WHERE pid = ? AND start_time = ?",
        pid,
        start_time,
    )
    .execute(pool)
    .await
    {
        tracing::warn!("Failed to clear persisted process {pid}: {error}");
    }
}

/// Looks up the start time, in Unix seconds, of each listed PID that is still running.
///
/// Only the listed processes are refreshed, on a blocking thread, so callers holding
/// content locks are not stalled by a full system scan.
pub(crate) async fn running_process_start_times(
    pids: Vec<i64>,
) -> crate::Result<std::collections::HashMap<i64, i64>> {
    Ok(tokio::task::spawn_blocking(move || {
        let pids = pids
            .into_iter()
            .filter_map(|pid| u32::try_from(pid).ok())
            .map(sysinfo::Pid::from_u32)
            .collect::<Vec<_>>();
        let mut system = sysinfo::System::new();
        system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&pids),
            false,
            sysinfo::ProcessRefreshKind::nothing(),
        );
        pids.iter()
            .filter_map(|pid| {
                system.process(*pid).map(|process| {
                    (i64::from(pid.as_u32()), process.start_time() as i64)
                })
            })
            .collect()
    })
    .await?)
}

pub(crate) async fn instance_has_running_process(
    instance_id: &str,
    state: &crate::State,
) -> crate::Result<bool> {
    if state.process_manager.launching.contains(instance_id)
        || state
            .process_manager
            .processes
            .iter()
            .any(|process| process.metadata.instance_id == instance_id)
    {
        return Ok(true);
    }

    let processes = sqlx::query!(
        "
		SELECT pid, start_time
		FROM processes
		WHERE instance_id = ?
		",
        instance_id,
    )
    .fetch_all(&state.pool)
    .await?;
    if processes.is_empty() {
        return Ok(false);
    }
    let start_times = running_process_start_times(
        processes.iter().map(|process| process.pid).collect(),
    )
    .await?;
    let mut running = false;
    for process in processes {
        let process_is_running =
            start_times.get(&process.pid).is_some_and(|started_at| {
                started_at.abs_diff(process.start_time) <= 2
            });
        if process_is_running {
            running = true;
        } else {
            clear_persisted_process(
                &state.pool,
                Some((process.pid, process.start_time)),
            )
            .await;
        }
    }
    Ok(running)
}

pub(crate) struct LaunchReservation {
    launching: Arc<dashmap::DashSet<String>>,
    instance_id: String,
    release_on_drop: bool,
}

impl Drop for LaunchReservation {
    fn drop(&mut self) {
        if self.release_on_drop {
            self.launching.remove(&self.instance_id);
        }
    }
}

#[derive(Default)]
pub struct ProcessManager {
    launching: Arc<dashmap::DashSet<String>>,
    processes: DashMap<Uuid, Process>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn reserve_launch(
        &self,
        instance_id: &str,
    ) -> crate::Result<LaunchReservation> {
        if !self.launching.insert(instance_id.to_owned()) {
            anyhow::bail!(crate::ErrorKind::LauncherError(format!(
                "instance {instance_id} is already launching"
            )));
        }
        Ok(LaunchReservation {
            launching: Arc::clone(&self.launching),
            instance_id: instance_id.to_owned(),
            release_on_drop: true,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn insert_new_process(
        &self,
        launch: LaunchReservation,
        instance_path: &str,
        instance_name: &str,
        sandbox_env: &SandboxEnv,
        mc_command: MinecraftCommand,
        wrapper: Option<Vec<String>>,
        post_exit_command: Option<String>,
        post_exit_env_vars: Vec<(String, String)>,
        xml_logging: bool,
        rpc_server: RpcServer,
        state: &Arc<State>,
        post_process_init: impl AsyncFnOnce(
            &ProcessMetadata,
            &RpcServer,
        ) -> crate::Result<()>,
    ) -> crate::Result<ProcessMetadata> {
        let instance_id = launch.instance_id.as_str();
        let executable = mc_command
            .jre_path
            .join("bin/java")
            .to_string_lossy()
            .into_owned();

        let instance_dir =
            state.directories.instances_dir().join(instance_path);
        let relative_log_path = PathBuf::from_iter(LAUNCHER_LOG_PATH);
        let log_path = instance_dir.join(&relative_log_path);

        clear_log_buffer(instance_id);

        let log_file =
            open_log(&instance_dir, &relative_log_path, instance_path)
                .await
                .map(Arc::new)
                .inspect_err(|error| {
                    tracing::warn!(
                        "Unable to write launcher log {}: {error}",
                        log_path.display()
                    );
                })
                .ok();

        let mut command =
            modrinth_sandbox::minecraft::setup_minecraft_command(mc_command)
                .await
                .map_err(|error| anyhow::Error::from_boxed(error.into()))?;

        let synced_options_dir = state.directories.synced_options_dir();

        command.ensure_dirs_exist.push(synced_options_dir.clone());
        command.read_write_paths.push(synced_options_dir);

        if let Some(mut wrapper) = wrapper {
            let wrapper_executable = wrapper.remove(0);
            let java = std::mem::replace(
                &mut command.executable,
                PathBuf::from(wrapper_executable),
            );
            let mut args =
                Vec::with_capacity(wrapper.len() + 1 + command.args.len());
            args.extend(wrapper.into_iter().map(Into::into));
            args.push(java.into_os_string().into());
            args.append(&mut command.args);
            command.args = args;
        }

        info!("spawning Minecraft process using sandbox {sandbox_env:?}");

        let session =
            state.file_watcher.session(instance_id, instance_dir).await;
        let mc_proc = sandbox_env
            .spawn(command)
            .await
            .map_err(|error| anyhow::Error::from_boxed(error.into()))?;

        let metadata = ProcessMetadata {
            uuid: Uuid::new_v4(),
            start_time: Utc::now(),
            instance_id: instance_id.to_string(),
            instance_path: instance_path.to_string(),
            instance_name: instance_name.to_string(),
        };

        // A dropped launch future must also reap its child. Only clear a row we wrote.
        let mut pending = scopeguard::guard(
            (launch, mc_proc, None),
            |(launch, child, key)| {
                tokio::spawn(cleanup_failed_launch(
                    launch,
                    child,
                    state.pool.clone(),
                    key,
                ));
            },
        );
        let (_, mc_proc, persisted_process) = &mut *pending;
        let rpc_address = rpc_server.address();
        let mut readers = Vec::with_capacity(2);
        let initialization_result: crate::Result<()> = async {
            for pipe in [mc_proc.stdout.take(), mc_proc.stderr.take()] {
                let pipe = pipe.context("missing Minecraft output pipe")?;
                #[cfg(unix)]
                let reader = Receiver::from_owned_fd(pipe.into())?;
                #[cfg(windows)]
                let reader = Blocking::new(pipe);

                let log_file = log_file.clone();
                let instance_id = metadata.instance_id.clone();
                let instance_path = metadata.instance_path.clone();
                let pool = state.pool.clone();
                readers.push(tokio::spawn(async move {
                    Process::process_output(
                        &instance_id,
                        &instance_path,
                        reader,
                        log_file,
                        xml_logging,
                        &pool,
                    )
                    .await;
                }));
            }

            if let Some(pid) = mc_proc.id() {
                let key = persist_process(
                    &state.pool,
                    pid,
                    &metadata,
                    &executable,
                    post_exit_command.as_deref(),
                )
                .await?;
                *persisted_process = Some(key);
            }

            info!(
                %rpc_address,
                log_path = %log_path.display(),
                "waiting for Minecraft launcher RPC initialization"
            );

            let mut child_poll =
                tokio::time::interval(Duration::from_millis(100));
            child_poll.set_missed_tick_behavior(
                tokio::time::MissedTickBehavior::Skip,
            );
            let timeout = tokio::time::sleep(LAUNCH_HANDSHAKE_TIMEOUT);
            tokio::pin!(timeout);
            let initialization = post_process_init(&metadata, &rpc_server);
            tokio::pin!(initialization);

            loop {
                tokio::select! {
                    result = &mut initialization => break result,
                    _ = &mut timeout => {
                        break Err(crate::ErrorKind::LauncherError(format!(
                            "Timed out waiting for Minecraft launcher initialization at {rpc_address}; see {}",
                            log_path.display(),
                        )).into());
                    }
                    _ = child_poll.tick() => {
                        match mc_proc.try_wait() {
                            Ok(Some(status)) => {
                                break Err(crate::ErrorKind::LauncherError(format!(
                                    "Minecraft launcher exited with {status} before initializing; see {}",
                                    log_path.display(),
                                )).into());
                            }
                            Ok(None) => {}
                            Err(error) => break Err(anyhow::Error::from_boxed(error.into())),
                        }
                    }
                }
            }
        }
        .await;

        let (launch, mc_proc, persisted_process) =
            scopeguard::ScopeGuard::into_inner(pending);
        if let Err(error) = initialization_result {
            tracing::error!("Failed to launch Minecraft: {error:#}");
            let exit_status = tokio::spawn(cleanup_failed_launch(
                launch,
                mc_proc,
                state.pool.clone(),
                persisted_process,
            ))
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "Minecraft cleanup task failed");
                None
            });
            let _ = tokio::time::timeout(
                OUTPUT_DRAIN_TIMEOUT,
                futures::future::join_all(readers.iter_mut()),
            )
            .await;
            for reader in &readers {
                reader.abort();
            }
            if let Some(status) = exit_status
                && let Err(e) = Process::append_to_log_file(
                    log_file.as_deref(),
                    &format!("\n# Process exited with status: {status}\n"),
                )
            {
                tracing::warn!("Failed to write exit status to log file: {e}");
            }

            let output = get_log_buffer(&metadata.instance_id);
            let output_tail = output
                .iter()
                .skip(output.len().saturating_sub(LAUNCH_FAILURE_OUTPUT_LINES))
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n");
            if output_tail.is_empty() {
                return Err(error);
            }
            return Err(ErrorKind::LauncherError(format!(
                "{error}. Last output:\n{output_tail}"
            ))
            .into());
        }
        info!(%rpc_address, "Minecraft launcher RPC initialization completed");

        let (exit, exited) = watch::channel(false);
        let (stop, requests) = mpsc::channel(1);
        self.processes.insert(
            metadata.uuid,
            Process {
                metadata: metadata.clone(),
                rpc_server,
                stop,
                exited,
            },
        );
        drop(launch);

        let manager = Process::sequential_process_manager(
            metadata.clone(),
            mc_proc,
            requests,
            exit,
            post_exit_command,
            post_exit_env_vars,
            persisted_process,
            log_file,
            Arc::clone(state),
            session,
        );
        let uuid = metadata.uuid;
        tokio::spawn(async move {
            if let Err(error) = manager.await {
                tracing::error!(%uuid, %error, "Process manager stopped unexpectedly");
            }
        });

        emit_process(
            &metadata.instance_id,
            metadata.uuid,
            ProcessPayloadType::Launched,
            "Launched Minecraft",
        )
        .await?;

        Ok(metadata)
    }

    pub fn get(&self, id: Uuid) -> Option<ProcessMetadata> {
        self.processes.get(&id).map(|x| x.metadata.clone())
    }

    pub fn get_rpc(&self, id: Uuid) -> Option<RpcServer> {
        self.processes.get(&id).map(|x| x.rpc_server.clone())
    }

    pub fn get_all(&self) -> Vec<ProcessMetadata> {
        self.processes
            .iter()
            .map(|x| x.value().metadata.clone())
            .collect()
    }

    pub async fn wait_for(&self, id: Uuid) -> crate::Result<()> {
        let exited = self
            .processes
            .get(&id)
            .map(|process| process.exited.clone());
        if let Some(exited) = exited {
            Self::wait_for_exit(exited).await?;
        }
        Ok(())
    }

    async fn wait_for_exit(
        mut exited: watch::Receiver<bool>,
    ) -> crate::Result<()> {
        exited
            .wait_for(|done| *done)
            .await
            .context("process monitor stopped before exit")?;
        Ok(())
    }

    pub async fn kill(&self, id: Uuid) -> crate::Result<()> {
        let Some((stop, exited)) = self
            .processes
            .get(&id)
            .map(|process| (process.stop.clone(), process.exited.clone()))
        else {
            return Ok(());
        };
        let (reply, result) = oneshot::channel();
        if stop.send(reply).await.is_ok()
            && let Ok(Err(error)) = result.await
        {
            return Err(error);
        }
        Self::wait_for_exit(exited).await
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProcessMetadata {
    pub uuid: Uuid,
    pub instance_id: String,
    pub instance_path: String,
    pub instance_name: String,
    pub start_time: DateTime<Utc>,
}

type StopRequest = oneshot::Sender<anyhow::Result<()>>;

#[derive(Debug)]
struct Process {
    metadata: ProcessMetadata,
    stop: mpsc::Sender<StopRequest>,
    exited: watch::Receiver<bool>,
    rpc_server: RpcServer,
}

#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[cfg_attr(
    feature = "export-ts",
    derive(ts_rs::TS, postcard_bindgen::PostcardBindings)
)]
pub struct Log4jEvent {
    pub timestamp_millis: Option<i64>,
    pub logger_name: Option<String>,
    pub level: Option<String>,
    pub thread_name: Option<String>,
    pub message: Option<String>,
    pub throwable: Option<String>,
}

impl Process {
    async fn process_output<R>(
        instance_id: &str,
        _instance_path: &str,
        reader: R,
        log_file: Option<Arc<File>>,
        xml_logging: bool,
        pool: &SqlitePool,
    ) where
        R: tokio::io::AsyncRead + Unpin,
    {
        let mut buf_reader = BufReader::new(reader);

        if xml_logging {
            let mut reader = Reader::from_reader(buf_reader);
            reader.config_mut().enable_all_checks(false);

            let mut buf = Vec::new();
            let mut current_event = Log4jEvent::default();
            let mut in_event = false;
            let mut in_message = false;
            let mut in_throwable = false;
            let mut current_content = String::new();

            loop {
                match reader.read_event_into_async(&mut buf).await {
                    Err(e) => {
                        tracing::error!(
                            "Error at position {}: {:?}",
                            reader.buffer_position(),
                            e
                        );
                        break;
                    }
                    // exits the loop when reaching end of file
                    Ok(Event::Eof) => break,

                    Ok(Event::Start(e)) => {
                        match e.name().as_ref() {
                            "log4j:Event" => {
                                // Reset for new event
                                current_event = Log4jEvent::default();
                                in_event = true;

                                // Extract attributes
                                for attr in e.attributes().flatten() {
                                    let key = attr.key.into_inner();
                                    let value = attr.value.into_owned();

                                    match key {
                                        "logger" => {
                                            current_event.logger_name =
                                                Some(value)
                                        }
                                        "level" => {
                                            current_event.level = Some(value)
                                        }
                                        "thread" => {
                                            current_event.thread_name =
                                                Some(value)
                                        }
                                        "timestamp" => {
                                            current_event.timestamp_millis =
                                                value.parse::<i64>().ok()
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            "log4j:Message" => {
                                in_message = true;
                                current_content = String::new();
                            }
                            "log4j:Throwable" => {
                                in_throwable = true;
                                current_content = String::new();
                            }
                            _ => {}
                        }
                    }
                    Ok(Event::End(e)) => {
                        match e.name().as_ref() {
                            "log4j:Message" => {
                                in_message = false;
                                current_event.message =
                                    Some(current_content.clone());
                            }
                            "log4j:Throwable" => {
                                in_throwable = false;
                                current_event.throwable =
                                    if current_content.is_empty() {
                                        None
                                    } else {
                                        Some(current_content.clone())
                                    };

                                // Write log entry + throwable to file
                                if let Some(formatted_log) =
                                    Self::format_log4j_entry(&current_event)
                                {
                                    if let Err(e) = Process::append_to_log_file(
                                        log_file.as_deref(),
                                        &formatted_log,
                                    ) {
                                        tracing::error!(
                                            "Failed to write to log file: {}",
                                            e
                                        );
                                    }

                                    if let Some(ref throwable) =
                                        current_event.throwable
                                        && let Err(e) =
                                            Process::append_to_log_file(
                                                log_file.as_deref(),
                                                throwable,
                                            )
                                    {
                                        tracing::error!(
                                            "Failed to write throwable to log file: {}",
                                            e
                                        );
                                    }
                                }

                                Self::emit_log4j_event(
                                    instance_id,
                                    &current_event,
                                );
                            }
                            "log4j:Event" => {
                                in_event = false;
                                // If no throwable was present, write the log entry at the end of the event
                                if current_event.message.is_some()
                                    && current_event.throwable.is_none()
                                {
                                    if let Some(formatted_log) =
                                        Self::format_log4j_entry(&current_event)
                                        && let Err(e) =
                                            Process::append_to_log_file(
                                                log_file.as_deref(),
                                                &formatted_log,
                                            )
                                    {
                                        tracing::error!(
                                            "Failed to write to log file: {}",
                                            e
                                        );
                                    }

                                    if let Some(timestamp_millis) =
                                        current_event.timestamp_millis
                                    {
                                        let timestamp =
                                            timestamp_millis.to_string();
                                        let message = current_event
                                            .message
                                            .as_deref()
                                            .unwrap_or("")
                                            .trim();
                                        if let Err(e) = Self::maybe_handle_server_join_logging(
											instance_id,
											&timestamp,
											message,
											pool,
                                        ).await {
                                            tracing::error!("Failed to handle server join logging: {e}");
                                        }
                                    }

                                    Self::emit_log4j_event(
                                        instance_id,
                                        &current_event,
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                    Ok(Event::Text(mut e)) => {
                        if in_message || in_throwable {
                            let text = e.xml11_content();
                            current_content.push_str(&text);
                        } else if !in_event
                            && !e.inplace_trim_end()
                            && !e.inplace_trim_start()
                        {
                            let text = e.xml11_content();
                            if let Err(e) = Process::append_to_log_file(
                                log_file.as_deref(),
                                &format!("{text}\n"),
                            ) {
                                tracing::error!(
                                    "Failed to write to log file: {}",
                                    e
                                );
                            }
                            Self::emit_legacy_log(instance_id, &text);
                        }
                    }
                    Ok(Event::CData(e)) if in_message || in_throwable => {
                        let text = e.xml11_content();
                        current_content.push_str(&text);
                    }
                    _ => (),
                }

                buf.clear();
            }
        } else {
            let mut line = String::new();

            while let Ok(bytes_read) = buf_reader.read_line(&mut line).await {
                if bytes_read == 0 {
                    break; // End of stream
                }

                if !line.is_empty() {
                    if let Err(e) =
                        Self::append_to_log_file(log_file.as_deref(), &line)
                    {
                        tracing::warn!("Failed to write to log file: {}", e);
                    }
                    Self::emit_legacy_log(instance_id, line.trim_ascii_end());
                    if let Err(e) = Self::maybe_handle_old_server_join_logging(
                        instance_id,
                        line.trim_ascii_end(),
                        pool,
                    )
                    .await
                    {
                        tracing::error!(
                            "Failed to handle old server join logging: {e}"
                        );
                    }
                }

                line.clear();
            }
        }
    }

    fn format_timestamp(timestamp_millis: Option<i64>) -> String {
        if let Some(timestamp_val) = timestamp_millis {
            let datetime_utc = if timestamp_val > i32::MAX as i64 {
                let secs = timestamp_val / 1000;
                let nsecs = ((timestamp_val % 1000) * 1_000_000) as u32;

                chrono::DateTime::<Utc>::from_timestamp(secs, nsecs)
                    .unwrap_or_default()
            } else {
                chrono::DateTime::<Utc>::from_timestamp_secs(timestamp_val)
                    .unwrap_or_default()
            };

            let datetime_local = datetime_utc.with_timezone(&chrono::Local);
            format!("[{}]", datetime_local.format("%H:%M:%S"))
        } else {
            "[??:??:??]".to_string()
        }
    }

    fn format_log4j_entry(event: &Log4jEvent) -> Option<String> {
        let message = event.message.as_ref()?;
        let thread = event.thread_name.as_deref().unwrap_or("");
        let level = event.level.as_deref().unwrap_or("");
        let logger = event.logger_name.as_deref().unwrap_or("");
        let formatted_time = Self::format_timestamp(event.timestamp_millis);

        Some(format!(
            "{} [{}] [{}{}]: {}\n",
            formatted_time,
            thread,
            if !logger.is_empty() {
                format!("{logger}/")
            } else {
                String::new()
            },
            level,
            message.trim()
        ))
    }

    fn emit_log4j_event(instance_id: &str, event: &Log4jEvent) {
        if let Some(formatted) = Self::format_log4j_entry(event) {
            push_log_line(instance_id, formatted.trim_end().to_string());
        }
        if let Some(ref throwable) = event.throwable {
            for line in throwable.lines().filter(|l| !l.is_empty()) {
                push_log_line(instance_id, line.to_string());
            }
        }

        #[cfg(feature = "tauri")]
        {
            let event_state = crate::EventState::get();
            let _ = event_state.send(crate::event::AppEvent::Log(LogPayload {
                instance_id: instance_id.to_string(),
                event: LogEvent::Log4j(event.clone()),
            }));
        }
        #[cfg(not(feature = "tauri"))]
        {
            let _ = (instance_id, event);
        }
    }

    fn emit_legacy_log(instance_id: &str, message: &str) {
        push_log_line(instance_id, message.to_string());

        #[cfg(feature = "tauri")]
        {
            let event_state = crate::EventState::get();
            let _ = event_state.send(crate::event::AppEvent::Log(LogPayload {
                instance_id: instance_id.to_string(),
                event: LogEvent::Legacy {
                    message: message.to_string(),
                },
            }));
        }
        #[cfg(not(feature = "tauri"))]
        {
            let _ = (instance_id, message);
        }
    }

    fn append_to_log_file(
        log_file: Option<&File>,
        line: &str,
    ) -> crate::Result<()> {
        let Some(mut log_file) = log_file else {
            return Ok(());
        };

        log_file
            .write_all(line.as_bytes())
            .context("writing process log")
    }

    async fn maybe_handle_server_join_logging(
        instance_id: &str,
        timestamp: &str,
        message: &str,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let timestamp = timestamp
            .parse::<i64>()
            .map(|x| x / 1000)
            .context("failed to parse timestamp")
            .and_then(|x| {
                Utc.timestamp_opt(x, 0)
                    .single()
                    .context("failed to convert timestamp to DateTime")
            })?;
        Self::parse_and_insert_server_join(
            instance_id,
            message,
            timestamp,
            pool,
        )
        .await
    }

    async fn maybe_handle_old_server_join_logging(
        instance_id: &str,
        line: &str,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        if let Some((timestamp, message)) = line.split_once(" [CLIENT] [INFO] ")
        {
            let timestamp =
                NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%d %H:%M:%S")?
                    .and_local_timezone(chrono::Local)
                    .map(|x| x.to_utc())
                    .single()
                    .unwrap_or_else(Utc::now);
            Self::parse_and_insert_server_join(
                instance_id,
                message,
                timestamp,
                pool,
            )
            .await
        } else {
            Self::parse_and_insert_server_join(
                instance_id,
                line,
                Utc::now(),
                pool,
            )
            .await
        }
    }

    async fn parse_and_insert_server_join(
        instance_id: &str,
        message: &str,
        timestamp: DateTime<Utc>,
        pool: &SqlitePool,
    ) -> crate::Result<()> {
        let Some(host_port_string) = message.strip_prefix("Connecting to ")
        else {
            return Ok(());
        };
        let Some((host, port_string)) = host_port_string.rsplit_once(", ")
        else {
            return Ok(());
        };
        let Some(port) = port_string.parse::<u16>().ok() else {
            return Ok(());
        };

        crate::state::server_join_log::JoinLogEntry {
            instance_id: instance_id.to_owned(),
            host: host.to_string(),
            port,
            join_time: timestamp,
        }
        .upsert(pool)
        .await?;
        {
            let instance_id = instance_id.to_owned();
            let host = host.to_owned();
            tokio::spawn(async move {
                let _ = emit_instance(
                    &instance_id,
                    InstancePayloadType::ServerJoined {
                        host,
                        port,
                        timestamp: timestamp.to_rfc3339(),
                    },
                )
                .await;
            });
        }

        Ok(())
    }

    /// One task owns the child. Stop requests and exit notifications never hold the process map lock.
    #[allow(clippy::too_many_arguments)]
    async fn sequential_process_manager(
        metadata: ProcessMetadata,
        mut child: SandboxChild,
        mut requests: mpsc::Receiver<StopRequest>,
        exit: watch::Sender<bool>,
        post_exit_command: Option<String>,
        post_exit_env_vars: Vec<(String, String)>,
        persisted_process: Option<(i64, i64)>,
        log_file: Option<Arc<File>>,
        state: Arc<State>,
        session: Arc<watch::Sender<()>>,
    ) -> crate::Result<()> {
        async fn update_playtime(
            last_updated_playtime: &mut Instant,
            instance_id: &str,
            force_update: bool,
            pool: &SqlitePool,
        ) {
            let elapsed = last_updated_playtime.elapsed().as_secs();
            if elapsed == 0 || (!force_update && elapsed < 60) {
                return;
            }

            if let Err(e) =
                crate::state::instances::commands::add_instance_recent_playtime(
                    instance_id,
                    elapsed,
                    pool,
                )
                .await
            {
                tracing::warn!(
                    "Failed to update playtime for instance {}: {}",
                    instance_id,
                    e
                );
            }
            *last_updated_playtime = Instant::now();
        }

        let ProcessMetadata {
            instance_id,
            instance_path,
            uuid,
            ..
        } = metadata;
        let mut last_updated_playtime = Instant::now();
        let mc_exit_status = loop {
            let delay = match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => Duration::from_millis(50),
                Err(error) if transient_wait_error(&error) => {
                    Duration::from_secs(5)
                }
                Err(error) => {
                    // Closing the exit channel fails waiters. Keep protection until exit can be verified.
                    if persisted_process.is_some() {
                        state.process_manager.processes.remove(&uuid);
                    }
                    return Err(error.context("Cannot monitor Minecraft exit"));
                }
            };
            tokio::select! {
                Some(reply) = requests.recv() => {
                    let _ = reply.send(child.kill().await);
                }
                _ = tokio::time::sleep(delay) => {
                    update_playtime(&mut last_updated_playtime, &instance_id, false, &state.pool).await;
                }
            }
        };
        drop(requests);
        drop(child);
        state.process_manager.processes.remove(&uuid);
        clear_persisted_process(&state.pool, persisted_process).await;
        drop(session);
        exit.send_replace(true);
        let sync_instance_id = instance_id.clone();
        let sync_state = Arc::clone(&state);
        tokio::spawn(async move {
            crate::instance::after_game_exit(&sync_instance_id, &sync_state)
                .await;
        });
        emit_process(
            &instance_id,
            uuid,
            ProcessPayloadType::Finished,
            "Exited process",
        )
        .await?;

        // Now fully complete- update playtime one last time
        update_playtime(
            &mut last_updated_playtime,
            &instance_id,
            true,
            &state.pool,
        )
        .await;

        // Publish play time update
        // Allow failure, it will be stored locally and sent next time
        // Sent in another thread as first call may take a couple seconds and hold up process ending
        let playtime_instance_id = instance_id.clone();
        tokio::spawn(async move {
            if let Err(e) =
                crate::api::instance::try_update_playtime_by_instance_id(
                    &playtime_instance_id,
                )
                .await
            {
                tracing::warn!(
                    "Failed to update playtime for instance {}: {}",
                    playtime_instance_id,
                    e
                );
            }
        });

        if let Err(e) = Process::append_to_log_file(
            log_file.as_deref(),
            &format!("\n# Process exited with status: {mc_exit_status}\n"),
        ) {
            tracing::warn!("Failed to write exit status to log file: {}", e);
        }
        drop(log_file);

        let _ = state
            .presence
            .discord_rpc
            .clear_to_default(true, &state.pool, &state.process_manager)
            .await;

        let _ = state.presence.friends_socket.update_status(None).await;

        #[cfg(feature = "tauri")]
        {
            let settings = crate::state::Settings::get(&state.pool).await?;
            if settings.refocus_on_game_close
                && let Some(window) =
                    crate::EventState::get_main_window().await?
            {
                window.unminimize()?;
                window.set_focus()?;
            }
        }

        if mc_exit_status.success() {
            // We do not wait on the post exist command to finish running! We let it spawn + run on its own.
            // This behaviour may be changed in the future
            if let Some(hook) = post_exit_command {
                let mut cmd = shlex::split(&hook)
                    .ok_or(ErrorKind::LauncherError(format!(
                        "invalid post-exit command {hook}",
                    )))?
                    .into_iter();

                if let Some(command) = cmd.next() {
                    let mut command = Command::new(command);

                    command.args(cmd).envs(post_exit_env_vars).current_dir(
                        state.directories.instances_dir().join(&instance_path),
                    );

                    command.spawn().context("starting post-exit command")?;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::running_process_start_times;

    #[tokio::test]
    async fn reads_start_time_of_running_process() {
        let pid = i64::from(std::process::id());
        let start_times = running_process_start_times(vec![pid, i64::MAX])
            .await
            .unwrap();

        let started_at = start_times[&pid];
        let now = chrono::Utc::now().timestamp();
        assert!(started_at > 0 && started_at <= now);
        assert_eq!(start_times.len(), 1);
    }
}
