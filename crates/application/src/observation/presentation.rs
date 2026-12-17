//! Present a failed observation using the same response layout as a completed query.

use super::Observation;
use crate::contracts::ProblemOutcome;
use serde::Serialize;
use serde_json::Value;
use trine::{
	NativePath,
	error::{Failure, FailureKind},
};
use workyard_core::Problem;

#[derive(Serialize)]
pub(crate) struct ObservationFailure {
	pub(crate) problem: Box<ProblemOutcome>,
	#[serde(skip)]
	pub(crate) explicit_workspace: Option<NativePath>,
}

impl ObservationFailure {
	pub(crate) fn new(problem: Problem, explicit_workspace: Option<NativePath>) -> Self {
		Self {
			problem: Box::new(problem.into()),
			explicit_workspace,
		}
	}
}

impl From<ObservationFailure> for Observation {
	fn from(failure: ObservationFailure) -> Self {
		Self {
			problem: Some(*failure.problem),
			explicit_workspace: failure.explicit_workspace,
			..Self::default()
		}
	}
}

pub(crate) fn map_payload<T: Serialize>(
	result: &Result<T, ObservationFailure>,
) -> Result<Value, Failure> {
	let payload = match result {
		Ok(outcome) => serde_json::to_value(outcome),
		Err(failure) => {
			// Use the same serialized fields as a completed observation.
			let mut payload = serde_json::to_value(Observation::default())
				.map_err(|error| Failure::new(FailureKind::EncodingFailed, error))?;
			serde_json::to_value(&failure.problem).map(|problem| {
				payload["problem"] = problem;
				payload
			})
		}
	};
	payload.map_err(|error| Failure::new(FailureKind::EncodingFailed, error))
}
