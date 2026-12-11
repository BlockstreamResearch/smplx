use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::secp256k1::ecdsa;
use simplicityhl::simplicity::bitcoin::{Address, Psbt, PublicKey};

#[cfg(feature = "provider")]
use crate::bitcoin::UTXO;
use crate::bitcoin::{BitcoinNetwork, FinalTransaction, PartialOutput};
use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::{Bitcoin, Target};

// The Bitcoin signer is step 2e. Until then, nothing reaches these hooks: a `Signer<Bitcoin>`
// can't be built without `address`.
impl SignerHooks for Bitcoin {
    type Blinding = ();

    fn account_path(_network: &BitcoinNetwork) -> DerivationPath {
        todo!("Bitcoin signer")
    }

    fn address(_public_key: &PublicKey, _network: &BitcoinNetwork) -> Address {
        todo!("Bitcoin signer")
    }

    fn blinding(_seed: &[u8], _address: &Address, _network: &BitcoinNetwork) {}

    fn sign_native_inputs(
        _signer: &Signer<Bitcoin>,
        _pst: &Psbt,
        _inputs: &[(usize, Option<&DerivationPath>)],
    ) -> Result<Vec<(PublicKey, ecdsa::Signature)>, SignerError> {
        todo!("Bitcoin signer")
    }

    #[cfg(feature = "provider")]
    fn fetch_utxos(_signer: &Signer<Bitcoin>) -> Result<Vec<UTXO>, SignerError> {
        todo!("Bitcoin signer")
    }

    #[cfg(feature = "provider")]
    fn funding_utxos(_signer: &Signer<Bitcoin>, _tx: &FinalTransaction) -> Result<Vec<UTXO>, SignerError> {
        todo!("Bitcoin signer")
    }

    fn native_input_weight() -> usize {
        todo!("Bitcoin signer")
    }

    fn change_output(_signer: &Signer<Bitcoin>, _tx: &FinalTransaction) -> Result<PartialOutput, SignerError> {
        todo!("Bitcoin signer")
    }

    fn change_minimum(_change: &PartialOutput) -> u64 {
        Bitcoin::DUST_THRESHOLD
    }

    fn change_needed(_tx: &FinalTransaction, _change_index: usize) -> bool {
        false
    }

    fn check_strict_fee(_tx: &FinalTransaction) -> Result<(), SignerError> {
        Ok(())
    }
}
