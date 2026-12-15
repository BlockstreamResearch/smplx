use std::collections::HashMap;
use std::sync::Arc;

use simplicityhl::num::U256;
use simplicityhl::value::ValueConstructible;
use simplicityhl::{Value, WitnessNameToValueMap, WitnessValues};

use smplx_sdk::target::Target;
use smplx_sdk::transaction::{DraftTransaction, RequiredSignature, SigMessage};
use smplx_sdk::wallet::Wallet;

use crate::execution::SetupError;
use crate::execution::SignedTransaction;

/// Checks that an accepted spend depends on its signatures.
pub(crate) struct AuthCheck<'a, T: Target> {
    wallet: &'a Wallet<T>,
    attacker: &'a Wallet<T>,
    transaction: &'a DraftTransaction<T>,
    signed_inputs: Vec<(usize, &'a str)>,
}

impl<'a, T: Target> AuthCheck<'a, T> {
    /// `None` when no program input requests a signature. Each signed input comes with its signature's witness name.
    pub(crate) fn new(
        wallet: &'a Wallet<T>,
        attacker: &'a Wallet<T>,
        transaction: &'a DraftTransaction<T>,
    ) -> Option<Self> {
        let signed_inputs: Vec<(usize, &str)> = transaction
            .inputs()
            .iter()
            .enumerate()
            .filter(|(_, input)| input.program_input.is_some())
            .filter_map(|(index, input)| match &input.required_sig {
                RequiredSignature::Program(signature) => Some((index, signature.name())),
                RequiredSignature::None | RequiredSignature::NativeEcdsa => None,
            })
            .collect();

        (!signed_inputs.is_empty()).then_some(Self {
            wallet,
            attacker,
            transaction,
            signed_inputs,
        })
    }

    /// The bypasses found, empty when every variant is rejected.
    ///
    /// # Errors
    /// Returns a [`SetupError`] when a variant cannot be signed or executed.
    pub(crate) fn run(&self) -> Result<Vec<String>, SetupError> {
        let wrong_key = self.accepted_inputs(self.attacker, &self.with_attacker_key())?;
        let replayed = self.accepted_inputs(self.wallet, &self.replayed())?;

        let mut bypasses = Vec::new();

        for &(index, name) in &self.signed_inputs {
            let bypass = match (wrong_key.contains(&index), replayed.contains(&index)) {
                (true, true) => format!("input {index} accepts any `{name}`, the signature is not checked"),
                (true, false) => format!("input {index} accepts a `{name}` signature from any key"),
                (false, true) => format!(
                    "input {index} accepts a `{name}` signature made for another transaction, so it can be replayed"
                ),
                (false, false) => continue,
            };

            bypasses.push(bypass);
        }

        Ok(bypasses)
    }

    /// The attacker also swaps any key the contract reads from the witness.
    fn with_attacker_key(&self) -> DraftTransaction<T> {
        let own_key = Self::key_value(self.wallet);
        let attacker_key = Self::key_value(self.attacker);

        let mut transaction = self.transaction.clone();

        for program_input in transaction
            .inputs_mut()
            .iter_mut()
            .filter_map(|input| input.program_input.as_mut())
        {
            let witness: HashMap<_, _> = program_input
                .witness
                .iter()
                .map(|(name, value)| {
                    let value = if *value == own_key {
                        attacker_key.clone()
                    } else {
                        value.clone()
                    };

                    (name.clone(), value)
                })
                .collect();

            program_input.witness = WitnessValues::from_map(witness);
        }

        transaction
    }

    /// Each signed input signs what it would sign for a transaction with a different sighash.
    fn replayed(&self) -> DraftTransaction<T> {
        let mut transaction = self.transaction.clone();

        for &(index, _) in &self.signed_inputs {
            let input = &mut transaction.inputs_mut()[index];

            let RequiredSignature::Program(signature) = &input.required_sig else {
                continue;
            };

            let message = signature.message().clone();
            let other_message = SigMessage::Custom(Arc::new(move |sighash: [u8; 32]| {
                message.digest(sighash.map(|byte| !byte))
            }));

            input.required_sig = RequiredSignature::Program(signature.clone().with_message(other_message));
        }

        transaction
    }

    fn accepted_inputs(&self, wallet: &Wallet<T>, transaction: &DraftTransaction<T>) -> Result<Vec<usize>, SetupError> {
        let signed = SignedTransaction::new(wallet, transaction)?;
        let mut accepted = Vec::new();

        for &(index, _) in &self.signed_inputs {
            if signed.run(index)?.is_accepted() {
                accepted.push(index);
            }
        }

        Ok(accepted)
    }

    fn key_value(wallet: &Wallet<T>) -> Value {
        Value::u256(U256::from_byte_array(wallet.get_schnorr_public_key().serialize()))
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::{Arguments, TemplateProgramWitness};

    use smplx_sdk::elements::{ElementsNetwork, PartialInput, Program, ProgramInput, Utxo};
    use smplx_sdk::transaction::ProgramSignature;

    use crate::config::DEFAULT_TEST_MNEMONIC;
    use crate::fuzz::core::ATTACKER_MNEMONIC;

    use super::*;

    struct Contract {
        source: &'static str,
        key_argument: bool,
        key_witness: bool,
        required_sig: Option<ProgramSignature>,
    }

    impl Contract {
        fn bypasses(self) -> Vec<String> {
            let wallet = Wallet::from_mnemonic(DEFAULT_TEST_MNEMONIC, ElementsNetwork::default_regtest());
            let attacker = Wallet::from_mnemonic(ATTACKER_MNEMONIC, ElementsNetwork::default_regtest());
            let key = AuthCheck::key_value(&wallet);

            let arguments = if self.key_argument {
                Arguments::from_map(HashMap::from([(
                    TemplateProgramWitness::parameter_from_str("KEY"),
                    key.clone(),
                )]))
            } else {
                Arguments::default()
            };
            let witness = if self.key_witness {
                WitnessValues::from_map(HashMap::from([(TemplateProgramWitness::witness_from_str("KEY"), key)]))
            } else {
                WitnessValues::default()
            };

            let program = Program::new(self.source, arguments);

            let mut utxo = Utxo::default();
            utxo.txout.script_pubkey = program.get_script_pubkey(wallet.get_network());

            let mut transaction = DraftTransaction::new();
            transaction.add_program_input(
                PartialInput::new(utxo),
                ProgramInput::new(Box::new(program), witness),
                self.required_sig,
            );

            let check = AuthCheck::new(&wallet, &attacker, &transaction).unwrap();

            assert_eq!(
                check.accepted_inputs(&wallet, &transaction).unwrap(),
                vec![0],
                "the honest spend must be accepted"
            );

            check.run().unwrap()
        }
    }

    #[test]
    fn finds_each_kind_of_bypass() {
        let signature = || Some(ProgramSignature::new("SIGNATURE"));

        let p2pk = Contract {
            source: "fn main() { jet::bip_0340_verify((param::KEY, jet::sig_all_hash()), witness::SIGNATURE) }",
            key_argument: true,
            key_witness: false,
            required_sig: signature(),
        };
        assert!(p2pk.bypasses().is_empty());

        let unchecked = Contract {
            source: "fn main() { let sig: Signature = witness::SIGNATURE; }",
            key_argument: false,
            key_witness: false,
            required_sig: signature(),
        };
        assert!(unchecked.bypasses()[0].contains("the signature is not checked"));

        let key_from_witness = Contract {
            source: "fn main() { jet::bip_0340_verify((witness::KEY, jet::sig_all_hash()), witness::SIGNATURE) }",
            key_argument: false,
            key_witness: true,
            required_sig: signature(),
        };
        assert!(key_from_witness.bypasses()[0].contains("from any key"));

        let constant_message = Contract {
            source: "fn main() { jet::bip_0340_verify((param::KEY, 0x0000000000000000000000000000000000000000000000000000000000000000), witness::SIGNATURE) }",
            key_argument: true,
            key_witness: false,
            required_sig: Some(
                ProgramSignature::new("SIGNATURE").with_message(SigMessage::Custom(Arc::new(|_| [0; 32]))),
            ),
        };
        assert!(constant_message.bypasses()[0].contains("can be replayed"));
    }
}
