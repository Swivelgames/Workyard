//! Read-only list capability.
mod action;
mod cli;
mod contract;
mod input;

use crate::{contracts::Progress, observation, presentation::cli::exit_status};
use trine::{
	Action, RegistrationError,
	application::{CliBinding, Entry},
	structured::StructuredBinding,
};

pub use action::list;
pub use contract::ListOutcome;
pub use input::ListInput;

type ListEntry = Entry<ListInput, ListOutcome, observation::ObservationFailure, Progress>;

pub(crate) fn build_entry() -> Result<ListEntry, RegistrationError> {
	let handler = Action::new("list", "List tasks and their repositories", action::execute)?;
	let cli = CliBinding::new(cli::bindings());
	let rpc = StructuredBinding::serde();
	let mcp = StructuredBinding::serde();

	Ok(Entry::new(handler)
		.map_payload(observation::map_payload)
		.cli(
			cli,
			|output| Ok(cli::ListView { output }),
			exit_status::result,
		)
		.rpc(rpc)
		.mcp(mcp)
		.mcp_observation())
}
