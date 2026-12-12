//! Host commands and presentation selection around the shared action catalog.
use clap::{Arg, Command, error::ErrorKind};
use clap_lex::OsStrExt;
use std::ffi::OsString;
use trine::{
	Cancellation,
	application::{Application, CliViewContext, Output},
	cli::{Parsed, completion, output_mode::json_requested},
	error::{Failure, FailureKind},
	mcp, rpc,
};
mod presentation;

const MCP_COMMAND: &str = "mcp";
const RPC_COMMAND: &str = "rpc";

// Recognize launchers before parsing so even malformed startup arguments use stderr.
pub(crate) fn protocol_requested(arguments: &[OsString]) -> bool {
	let mut arguments = arguments.iter().skip(1);
	while let Some(argument) = arguments.next() {
		if argument == "--workspace" {
			arguments.next();
		} else if argument != "--json" && !argument.starts_with("--workspace=") {
			return argument == MCP_COMMAND || argument == RPC_COMMAND;
		}
	}
	false
}

pub(crate) fn run(mut arguments: Vec<OsString>, output: CliViewContext) -> Result<u8, Failure> {
	let mut application = workyard_application::application()
		.map_err(|error| Failure::message(FailureKind::ContractViolation, error.to_string()))?;

	let completing = completion::requested();
	let settings = if completing || protocol_requested(&arguments) {
		None
	} else {
		presentation::load(&application, &arguments)
			.map_err(|error| Failure::new(FailureKind::InvalidInput, error))?
	};
	let default_brand = settings
		.and_then(|identity| identity.display_name.as_ref())
		.is_none();
	if arguments.len() == 1 {
		if default_brand {
			write(
				&output,
				concat!("workyard ", env!("CARGO_PKG_VERSION"), "\n").as_bytes(),
			)?;
		}
		arguments.push("--help".into());
	}
	if default_brand {
		application.cli_heading(heading(&output.stdout));
	}

	let mut command = presentation::configure_help(command(&application));
	if completing {
		let bytes = std::env::current_dir()
			.ok()
			.and_then(|cwd| completion::respond(command, arguments, &cwd).ok())
			.unwrap_or_default();
		write(&output, &bytes)?;
		return Ok(0);
	}

	let matches = match command.clone().try_get_matches_from(arguments.clone()) {
		Ok(matches) => matches,
		Err(error)
			if matches!(
				error.kind(),
				ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
			) =>
		{
			write(&output, error.to_string().as_bytes())?;
			return Ok(0);
		}
		Err(error) => return Err(Failure::new(FailureKind::InvalidInput, error)),
	};

	match matches.subcommand() {
		Some((transport @ (MCP_COMMAND | RPC_COMMAND), _)) => {
			application
				.configure_server(&matches)
				.map_err(|error| Failure::new(FailureKind::InvalidInput, error))?;

			let cancellation = signal_cancellation()?;
			if transport == MCP_COMMAND {
				mcp::run_stdio(&application, cancellation)?;
			} else {
				rpc::run_stdio(&application, cancellation)?;
			}
			Ok(0)
		}
		Some(("completion", matches)) => {
			reject_json(&arguments, "completion")?;
			let shell = matches.get_one::<String>("shell").expect("required shell");
			let shell = shell.parse().expect("validated shell");
			write(&output, &completion::generate(&mut command, shell))?;
			Ok(0)
		}
		_ => run_action(&application, arguments, output),
	}
}

fn heading(output: &Output) -> String {
	let version = env!("CARGO_PKG_VERSION");
	let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
	let dumb = std::env::var_os("TERM").is_some_and(|value| value == "dumb");
	if !output.is_terminal() || no_color || dumb {
		return format!("\n  🔨 Workyard (v{version})\n");
	}

	format!("\n  \x1b[33m🔨 \x1b[1mWorkyard\x1b[0m \x1b[36m(v{version})\x1b[0m\n")
}

fn command(application: &Application) -> Command {
	let shell =
		Arg::new("shell")
			.required(true)
			.value_parser(["bash", "zsh", "fish", "powershell"]);
	let completion = Command::new("completion")
		.about("Print a shell completion script")
		.arg(shell);
	let mcp = Command::new(MCP_COMMAND).about("Serve agent tools over standard input/output");
	let rpc = Command::new(RPC_COMMAND).about("Serve JSON-RPC over standard input/output");

	application
		.cli_command()
		.subcommand(mcp)
		.subcommand(rpc)
		.subcommand(completion)
}

fn reject_json(arguments: &[OsString], command: &str) -> Result<(), Failure> {
	if json_requested(arguments) {
		return Err(Failure::message(
			FailureKind::InvalidInput,
			format!("--json cannot be combined with {command}"),
		));
	}
	Ok(())
}

fn run_action(
	application: &Application,
	arguments: Vec<OsString>,
	output: CliViewContext,
) -> Result<u8, Failure> {
	let parsed = application
		.parse_cli(arguments)
		.map_err(|error| Failure::new(FailureKind::InvalidInput, error))?;
	match parsed {
		Parsed::Display(text) => {
			write(&output, text.as_bytes())?;
			Ok(0)
		}
		Parsed::Input(prepared) => {
			let report = prepared
				.run(output, signal_cancellation()?)
				.map_err(|error| Failure::message(error.kind(), error.to_string()))?;
			Ok(report.exit_code())
		}
	}
}

fn signal_cancellation() -> Result<Cancellation, Failure> {
	let cancellation = Cancellation::new();
	let signal = cancellation.clone();
	ctrlc::set_handler(move || signal.cancel())
		.map_err(|error| Failure::new(FailureKind::Unavailable, error))?;
	Ok(cancellation)
}

fn write(output: &CliViewContext, bytes: &[u8]) -> Result<(), Failure> {
	output
		.stdout
		.write_all(bytes)
		.map_err(|error| Failure::new(FailureKind::OutputFailed, error))
}
