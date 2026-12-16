use simplicityhl::elements::encode;

/// A program input's witness that the caller sets once every `sighash_all` is final,
/// such as a hash-based signature.
///
/// The program can't run before the caller signs, so fee estimates don't run the program. They
/// count its witness stack as `max_stack_bytes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalWitness {
    max_stack_bytes: usize,
}

impl ExternalWitness {
    /// The largest bound the wallet accepts: the weight of the largest standard transaction. Each
    /// witness byte weighs one unit, so a larger stack can't be relayed.
    pub const MAX_STACK_BYTES: usize = 400_000;

    /// A witness whose final stack serializes to at most `max_stack_bytes`.
    ///
    /// The bound covers the serialized stack with its item count and length prefixes: the
    /// Simplicity witness, the program, the CMR, the control block and, on Bitcoin, any padding.
    /// The control block grows by 32 bytes for each level of the program's Taproot tree.
    ///
    /// The wallet refuses a bound above [`ExternalWitness::MAX_STACK_BYTES`], or one below the
    /// parts of the stack that don't depend on the witness.
    #[must_use]
    pub const fn new(max_stack_bytes: usize) -> Self {
        Self { max_stack_bytes }
    }

    /// The most bytes the final witness stack serializes to.
    #[must_use]
    pub const fn max_stack_bytes(self) -> usize {
        self.max_stack_bytes
    }

    /// The smallest one-item stack that serializes to at least `max_stack_bytes`, for measuring
    /// the fee.
    pub(crate) fn placeholder_stack(self) -> Vec<Vec<u8>> {
        let mut stack = vec![Vec::new()];

        // The item count and the item's length prefix take 2 to 10 bytes
        stack[0].resize(self.max_stack_bytes.saturating_sub(10), 0);

        while encode::serialize(&stack).len() < self.max_stack_bytes {
            stack[0].push(0);
        }

        stack
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_stack_covers_the_bound() {
        for max_stack_bytes in [0, 1, 2, 3, 254, 255, 256, 257, 258, 1_000, 65_537, 65_538, 65_539] {
            let stack = ExternalWitness::new(max_stack_bytes).placeholder_stack();
            let stack_bytes = encode::serialize(&stack).len();

            assert!(
                stack_bytes >= max_stack_bytes,
                "{stack_bytes} bytes for {max_stack_bytes}"
            );
            assert!(
                stack_bytes <= max_stack_bytes.max(2) + 2,
                "{stack_bytes} bytes for {max_stack_bytes}"
            );
        }
    }
}
