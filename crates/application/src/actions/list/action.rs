use super::{ListInput, ListOutcome};
use crate::{contracts::Progress, execution::blocking_action, observation::ObservationFailure};
use trine::InvocationContext;

/// List active tasks and recent retirements from workspace state.
pub async fn list(
	input: ListInput,
	context: InvocationContext<Progress>,
) -> Result<ListOutcome, ListOutcome> {
	execute(input, context)
		.await
		.map_err(|failure| ListOutcome(failure.into()))
}

pub(super) async fn execute(
	input: ListInput,
	context: InvocationContext<Progress>,
) -> Result<ListOutcome, ObservationFailure> {
	blocking_action(run(input, context)).await
}

async fn run(
	input: ListInput,
	context: InvocationContext<Progress>,
) -> Result<ListOutcome, ObservationFailure> {
	crate::observation::read(
		None,
		input.workspace,
		crate::observation::Selection::Inventory,
		context,
	)
	.await
	.map(ListOutcome)
}
