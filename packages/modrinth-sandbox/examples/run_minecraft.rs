use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, PipeReader, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
use modrinth_sandbox::{
    SandboxArg, SandboxEnv, SandboxStdio,
    api::{SandboxApiLauncher, SandboxApiService},
    minecraft::{MinecraftCommand, setup_minecraft_command},
};
use serde::Deserialize;
use tracing::info;
use uuid::Uuid;

#[derive(Debug, clap::Parser)]
struct Cli {
    #[arg(long, value_name = "PATH")]
    manifest: PathBuf,
}

#[derive(Deserialize)]
struct LaunchManifest {
    java: PathBuf,
    jvm_args: Vec<String>,
    classpath: Vec<PathBuf>,
    main_class: String,
    game_args: Vec<String>,
    environment: BTreeMap<String, String>,
    read_only_paths: Vec<PathBuf>,
    read_write_paths: Vec<PathBuf>,
    working_directory: PathBuf,
    launcher_files_dir: PathBuf,
    api_port: u16,
}

struct TestLogin {
    access_token: Arc<str>,
}

impl SandboxApiLauncher for TestLogin {
    fn login(
        &self,
        _uuid: Uuid,
        token: tokio::sync::oneshot::Sender<Arc<str>>,
    ) {
        let _ = token.send(self.access_token.clone());
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    if modrinth_sandbox::helper::run_default()? {
        return Ok(());
    }
    let cli = <Cli as clap::Parser>::parse();
    tracing_subscriber::fmt().init();

    let env = SandboxEnv::new()
        .await
        .context("creating sandbox environment")?;
    info!("using environment {env:?}");

    let command = setup_minecraft_command(minecraft_command(&cli.manifest)?)
        .await
        .context("preparing Minecraft sandbox command")?;
    let mut child = env
        .spawn(command)
        .await
        .context("spawning process in sandbox")?;

    let stdout = forward_pipe(
        child.stdout.take().expect("Minecraft stdout is piped"),
        || std::io::stdout().lock(),
    );
    let stderr = forward_pipe(
        child.stderr.take().expect("Minecraft stderr is piped"),
        || std::io::stderr().lock(),
    );

    let status = child
        .wait()
        .await
        .context("waiting for Minecraft in sandbox")?;

    stdout
        .await
        .context("joining stdout reader task")?
        .context("forwarding Minecraft stdout")?;
    stderr
        .await
        .context("joining stderr reader task")?
        .context("forwarding Minecraft stderr")?;

    ensure!(status.success(), "sandboxed Minecraft exited with {status}");

    Ok(())
}

fn minecraft_command(manifest_path: &Path) -> Result<MinecraftCommand> {
    let manifest = std::fs::read(manifest_path).with_context(|| {
        format!("reading launch manifest {}", manifest_path.display())
    })?;
    let mut manifest: LaunchManifest = serde_json::from_slice(&manifest)
        .with_context(|| {
            format!("parsing launch manifest {}", manifest_path.display())
        })?;
    let jre_path = manifest
        .java
        .parent()
        .and_then(Path::parent)
        .context("Java executable must be inside a runtime's bin directory")?
        .to_path_buf();
    let uuid = manifest
        .environment
        .get("MC_UUID")
        .context("launch environment is missing MC_UUID")?
        .parse::<Uuid>()
        .context("parsing MC_UUID")?;
    let access_token = manifest
        .environment
        .get("MC_ACCESS_TOKEN")
        .context("launch environment is missing MC_ACCESS_TOKEN")?
        .clone();
    let api_child = SandboxApiService::new(
        manifest.api_port,
        Arc::new(TestLogin {
            access_token: Arc::from(access_token.as_str()),
        }),
    )
    .start(uuid);
    let dummy_access_token = api_child.get_dummy_access_token();
    replace_access_token(
        &mut manifest.game_args,
        &access_token,
        &dummy_access_token,
    );
    manifest
        .environment
        .insert("MC_ACCESS_TOKEN".into(), dummy_access_token.to_string());

    let mut command = MinecraftCommand::default();
    command.sandbox_api_child = Some(api_child);
    command.jre_path = jre_path;
    command.classpath = manifest.classpath;
    command.natives_path = manifest
        .environment
        .get("MC_NATIVE_DIR")
        .context("launch environment is missing MC_NATIVE_DIR")?
        .into();
    command.assets_path = manifest
        .environment
        .get("MC_ASSETS_DIR")
        .context("launch environment is missing MC_ASSETS_DIR")?
        .into();
    command.instance_path = manifest.working_directory.clone();
    command.launcher_files_dir = Some(manifest.launcher_files_dir);
    command.read_only_paths = manifest.read_only_paths;
    command.read_write_paths = manifest.read_write_paths;
    command.jvm_args = manifest
        .jvm_args
        .into_iter()
        .map(SandboxArg::from)
        .collect();
    command.main_class = manifest.main_class.into();
    command.main_class_args = manifest
        .game_args
        .into_iter()
        .map(SandboxArg::from)
        .collect();
    command.extra_environment = manifest
        .environment
        .into_iter()
        .map(|(key, value)| (key.into(), value.into()))
        .collect();
    command.allow_network = true;
    command.stdin = SandboxStdio::Null;
    command.stdout = SandboxStdio::Pipe;
    command.stderr = SandboxStdio::Pipe;
    Ok(command)
}

fn replace_access_token(
    arguments: &mut [String],
    access_token: &str,
    dummy_access_token: &str,
) {
    for index in 0..arguments.len() {
        if arguments[index] == "--accessToken" {
            if let Some(value) = arguments.get_mut(index + 1)
                && value == access_token
            {
                *value = dummy_access_token.to_owned();
            }
        } else if arguments[index] == format!("--accessToken={access_token}") {
            arguments[index] = format!("--accessToken={dummy_access_token}");
        }
    }
}

fn forward_pipe<W>(
    pipe: PipeReader,
    make_output: fn() -> W,
) -> tokio::task::JoinHandle<std::io::Result<()>>
where
    W: Write + 'static,
{
    tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(pipe);
        let mut line = String::new();

        while reader.read_line(&mut line)? != 0 {
            let mut output = make_output();
            write!(output, "child: {line}")?;
            if !line.ends_with('\n') {
                writeln!(output)?;
            }
            output.flush()?;
            line.clear();
        }

        Ok(())
    })
}
