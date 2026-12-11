use simplicityhl::elements::Address;
use simplicityhl::simplicity::bitcoin::secp256k1::SECP256K1;

use elements_miniscript::bitcoin::{PrivateKey, PublicKey};

use crate::descriptor::Descriptor;
use crate::target::Elements;

impl Descriptor<Elements> {
    /// The address with its SLIP-77 blinding key. Funds sent here arrive confidential.
    #[must_use]
    pub fn get_confidential_address(&self) -> Address {
        self.address.to_confidential(self.get_blinding_public_key().inner)
    }

    /// The public key of [`Descriptor::get_blinding_private_key`].
    #[must_use]
    pub fn get_blinding_public_key(&self) -> PublicKey {
        self.get_blinding_private_key().public_key(SECP256K1)
    }

    /// The private key that blinds and unblinds the address's outputs, derived from the master
    /// SLIP-77 key and the address's script. It can't spend.
    #[must_use]
    pub fn get_blinding_private_key(&self) -> PrivateKey {
        let key = self
            .master_blinding_key
            .blinding_private_key(&self.address.script_pubkey());

        PrivateKey::new(key, self.network)
    }
}
