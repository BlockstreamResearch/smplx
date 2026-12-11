use std::fmt;
use std::fmt::{Debug, Display, Formatter};

use crate::provider::{ProviderError, ProviderTrait};
use crate::target::Target;

/// The ID of a broadcast transaction, with the provider it was broadcast through.
///
/// `Display` and `Debug` print the transaction ID.
#[derive(Clone, Copy)]
pub struct TxReceipt<'a, T: Target> {
    provider: &'a dyn ProviderTrait<T>,
    tx_id: T::Txid,
}

impl<T: Target> Display for TxReceipt<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.tx_id, f)
    }
}

impl<T: Target> Debug for TxReceipt<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.tx_id, f)
    }
}

impl<T: Target> AsRef<T::Txid> for TxReceipt<'_, T> {
    fn as_ref(&self) -> &T::Txid {
        &self.tx_id
    }
}

impl<'a, T: Target> TxReceipt<'a, T> {
    /// Creates a receipt for `tx_id`, broadcast through `provider`.
    pub fn new(provider: &'a dyn ProviderTrait<T>, tx_id: T::Txid) -> Self {
        Self { provider, tx_id }
    }

    /// Returns the ID of the broadcast transaction.
    #[must_use]
    pub fn txid(self) -> T::Txid {
        self.tx_id
    }

    /// Blocks until the transaction has one confirmation, using [`ProviderTrait::wait`].
    ///
    /// # Errors
    /// Returns `ProviderError::Confirmation` if the transaction doesn't confirm before the provider
    /// stops waiting, or another `ProviderError` if a request fails.
    #[inline]
    pub fn wait(&self) -> Result<(), ProviderError> {
        self.provider.wait(&self.tx_id)
    }
}
