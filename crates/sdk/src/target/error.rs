/// Errors from parsing a target name.
#[derive(Debug, thiserror::Error)]
pub enum TargetError {
    /// The name is neither `elements` nor `bitcoin`.
    #[error("Target should be `elements` or `bitcoin`, got: {0}")]
    UnknownTarget(String),
}
