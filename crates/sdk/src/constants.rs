/// A placeholder for a witness signature that the wallet replaces, for example at the end of a
/// [`ProgramSignature::at_path`](crate::transaction::ProgramSignature::at_path) path.
pub const DUMMY_SIGNATURE: [u8; 64] = [1; 64];
