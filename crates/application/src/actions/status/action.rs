use super::{StatusInput, StatusOutcome};
use crate::{contracts::Progress, execution::blocking_action, observation::ObservationFailure};
use trine::InvocationContext;

/// Inspect live Git state for the selected task or active workspace tasks.
pub async fn status(
	input: StatusInput,
	context: InvocationContext<Progress>,
) -> Result<StatusOutcome, StatusOutcome> {
	execute(input, context)
		.await
		.map_err(|failure| StatusOutcome(failure.into()))
}

pub(super) async fn execute(
	input: StatusInput,
	context: InvocationContext<Progress>,
) -> Result<StatusOutcome, ObservationFailure> {
	blocking_action(run(input, context)).await
}

async fn run(
	input: StatusInput,
	context: InvocationContext<Progress>,
) -> Result<StatusOutcome, ObservationFailure> {
	crate::observation::read(
		input.task,
		input.workspace,
		crate::observation::Selection::Active,
		context,
	)
	.await
	.map(StatusOutcome)
}
