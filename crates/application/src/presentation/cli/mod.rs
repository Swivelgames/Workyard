mod project_bindings;
pub(crate) use project_bindings::project_bindings;
pub(crate) mod completion;
pub(crate) mod exit_status;
pub(crate) mod render;

pub(crate) const WORKSPACE: &str = "workspace";

/// Every workspace-scoped action accepts the same native directory selector.
pub(crate) fn workspace_binding(bindings: trine::cli::Bindings) -> trine::cli::Bindings {
	bindings.option(WORKSPACE, WORKSPACE).native_path(WORKSPACE)
}
