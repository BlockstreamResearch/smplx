mod bitcoin;
mod core;
mod elements;
mod error;

pub use bitcoin::Bitcoin;
pub use core::{Target, TargetKind};
pub use elements::Elements;
pub use error::TargetError;
