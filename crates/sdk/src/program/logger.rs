use std::collections::HashMap;
use std::{cell::RefCell, fmt::Write};

use simplicityhl::ast::JetHinter;
use simplicityhl::debug::DebugSymbols;
use simplicityhl::simplicity::bitcoin::Weight;
use simplicityhl::simplicity::node::{Node, Redeem};
use simplicityhl::tracker::{DefaultTracker, TrackerLogLevel};

thread_local! {
    pub(super) static PROGRAM_LOGGER: RefCell<ProgramLogger> = RefCell::new(ProgramLogger { logs: HashMap::new() });
}

/// Helper struct for gathering info from `node.bounds()`.
pub struct CostInfo {
    /// truncated cmr
    pub cmr: [u8; 8],
    /// execution cost in weight units, rounded up
    pub cost: u32,
    /// program size in bytes
    pub program_size: usize,
    /// witness size in bytes
    pub witness_size: usize,
}

/// Helper struct for gathering info about a specific program execution.
#[derive(Default)]
pub struct ProgramInfo {
    /// Cost metrics from the most recent program execution.
    pub cost_info: Option<CostInfo>,
    /// Execution trace lines in insertion order.
    pub trace_buffer: Vec<String>,
}

/// Buffers program execution output, per input and per thread, until it is printed.
///
/// With [`Verbosity`](crate::global::Verbosity) `Debug` or `Trace`, every
/// [`ProgramTrait::finalize`](super::ProgramTrait::finalize) and
/// [`ProgramTrait::finalize_unverified`](super::ProgramTrait::finalize_unverified) replaces its
/// input's buffer, so only the last run's output is kept. The wallet's `estimate*` methods print the buffers after
/// measuring, and its `finalize*` methods after signing, or after measuring when that fails.
/// Measuring runs every program with its signature checks passing. Code that calls
/// `ProgramTrait::finalize` or `Wallet::sign_tx` directly must call [`ProgramLogger::flush_logs`]
/// to see the output, except in a regular `simplex` test, which flushes when its context drops.
pub struct ProgramLogger {
    /// A mapping of program ids to program logs
    pub logs: HashMap<usize, ProgramInfo>,
}

impl ProgramLogger {
    /// Mirrors [`DefaultTracker::with_log_level`] with buffered sinks instead of stderr.
    /// Clears any previously buffered `input_index` logs before configuring the tracker.
    /// `jet_hinter` names the jets of the program's target.
    #[must_use]
    pub fn make_tracker(
        input_index: usize,
        debug_symbols: &DebugSymbols,
        jet_hinter: Box<dyn JetHinter>,
        log_level: TrackerLogLevel,
    ) -> DefaultTracker<'_> {
        Self::clear_program_logs(input_index);

        let tracker = DefaultTracker::build(debug_symbols, jet_hinter);

        let tracker = if log_level >= TrackerLogLevel::Debug {
            tracker.with_debug_sink(move |label, value| {
                Self::buffer_trace_log(input_index, format!("  DBG: {label} = {value}"));
            })
        } else {
            tracker
        };

        let tracker = if log_level >= TrackerLogLevel::Warning {
            tracker.with_warning_sink(move |msg| {
                Self::buffer_trace_log(input_index, format!("  WARN: {msg}"));
            })
        } else {
            tracker
        };

        if log_level >= TrackerLogLevel::Trace {
            tracker.with_jet_trace_sink(move |jet, args, result| {
                let mut msg = format!("  {jet:?}(");

                if let Some(args) = args {
                    for (i, arg) in args.iter().enumerate() {
                        if i > 0 {
                            msg.push_str(", ");
                        }
                        let _ = write!(msg, "{arg}");
                    }
                } else {
                    msg.push_str("...");
                }

                match result {
                    Some(value) => {
                        let _ = write!(msg, ") = {value}");
                    }
                    None => msg.push_str(") -> [failed]"),
                }

                Self::buffer_trace_log(input_index, msg);
            })
        } else {
            tracker
        }
    }

    /// Buffers a line of execution trace output.
    pub fn buffer_trace_log(input_index: usize, tracker_logs: String) {
        PROGRAM_LOGGER.with(|logger| {
            let mut logger = logger.borrow_mut();
            let program_log = logger.logs.entry(input_index).or_insert(ProgramInfo::default());

            program_log.trace_buffer.push(tracker_logs);
        });
    }

    /// Extracts and buffers cost metrics from the given redeem node.
    ///
    /// Overwrites any previously buffered cost info.
    pub fn buffer_cost_log(input_index: usize, node: &Node<Redeem>) {
        let bounds = node.bounds();
        // Rounds up, like the consensus budget comparison. A `Cost` fits in `u32` milli weight units.
        let cost = u32::try_from(Weight::from(bounds.cost).to_wu()).unwrap_or(u32::MAX);
        let encoded = node.to_vec_with_witness();
        let (program_size, witness_size) = (encoded.0.len(), encoded.1.len());
        let cmr_bytes = node.cmr().to_byte_array();

        PROGRAM_LOGGER.with(|logger| {
            let mut logger = logger.borrow_mut();
            let program_log = logger.logs.entry(input_index).or_insert(ProgramInfo::default());

            program_log.cost_info = Some(CostInfo {
                cmr: std::array::from_fn(|i| cmr_bytes[i]),
                cost,
                program_size,
                witness_size,
            });
        });
    }

    /// Flushes all buffered cost and trace output to stderr, then clears buffers.
    ///
    /// Cost metrics are printed first, followed by execution trace lines in
    /// insertion order.
    ///
    /// Call this on successful transaction finalization.
    pub fn flush_logs() {
        PROGRAM_LOGGER.with(|logger| {
            let logger = logger.borrow();

            for (input_index, program_log) in &logger.logs {
                if let Some(cost_info) = &program_log.cost_info {
                    let cmr_hex: String = cost_info.cmr.iter().fold(String::new(), |mut output, b| {
                        let _ = write!(output, "{b:02x}");
                        output
                    });

                    eprintln!(
                        "Program info: input={}  cmr=[{}]  cost={}wu  prog={}b  witness={}b",
                        input_index, cmr_hex, cost_info.cost, cost_info.program_size, cost_info.witness_size,
                    );
                }

                if !program_log.trace_buffer.is_empty() {
                    eprintln!("───────────── trace ─────────────");

                    for msg in &program_log.trace_buffer {
                        eprintln!("{msg}");
                    }

                    eprintln!();
                }
            }
        });

        Self::clear_logs();
    }

    /// Discards specific program buffered output without printing.
    pub fn clear_program_logs(input_index: usize) {
        PROGRAM_LOGGER.with(|logger| {
            logger.borrow_mut().logs.remove(&input_index);
        });
    }

    /// Discards all buffered output without printing.
    pub fn clear_logs() {
        PROGRAM_LOGGER.with(|logger| {
            logger.borrow_mut().logs.clear();
        });
    }

    /// A guard that flushes the buffered output when dropped, on every return path.
    #[must_use]
    pub(crate) fn flush_on_drop() -> FlushGuard {
        FlushGuard
    }
}

/// Flushes the buffered output when dropped. See [`ProgramLogger::flush_on_drop`].
pub(crate) struct FlushGuard;

impl Drop for FlushGuard {
    fn drop(&mut self) {
        ProgramLogger::flush_logs();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_logs_can_be_cleared_per_program_or_globally() {
        ProgramLogger::clear_logs();
        ProgramLogger::buffer_trace_log(1, "first".to_string());
        ProgramLogger::buffer_trace_log(2, "second".to_string());

        PROGRAM_LOGGER.with(|logger| assert_eq!(logger.borrow().logs.len(), 2));

        ProgramLogger::clear_program_logs(1);

        PROGRAM_LOGGER.with(|logger| assert!(!logger.borrow().logs.contains_key(&1)));
        PROGRAM_LOGGER.with(|logger| {
            let logger = logger.borrow();
            assert_eq!(logger.logs.len(), 1);
            assert!(logger.logs.contains_key(&2));
        });

        ProgramLogger::clear_logs();

        PROGRAM_LOGGER.with(|logger| assert!(logger.borrow().logs.is_empty()));
    }
}
