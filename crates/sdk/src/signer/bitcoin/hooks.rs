use simplicityhl::simplicity::bitcoin::bip32::DerivationPath;
use simplicityhl::simplicity::bitcoin::secp256k1::ecdsa;
use simplicityhl::simplicity::bitcoin::{Psbt, PublicKey};

use crate::signer::core::Signer;
use crate::signer::error::SignerError;
use crate::signer::hooks::SignerHooks;
use crate::target::Bitcoin;

// The Bitcoin signer is step 2e. Until then, nothing reaches these hooks: no `Signer<Bitcoin>` or
// `Wallet<Bitcoin>` can be built while `account_path` is a `todo!`.
impl SignerHooks for Bitcoin {
    fn sign_native_inputs(
        _signer: &Signer<Bitcoin>,
        _pst: &Psbt,
        _inputs: &[(usize, Option<&DerivationPath>)],
    ) -> Result<Vec<(PublicKey, ecdsa::Signature)>, SignerError> {
        todo!("Bitcoin signer")
    }
}
