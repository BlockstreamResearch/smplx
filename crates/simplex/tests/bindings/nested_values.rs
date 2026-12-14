use simplex::include_simf;
use simplex::elements::{ElementsNetwork, Program, Script};
use simplex::simplicityhl::elements::secp256k1_zkp::XOnlyPublicKey;
use simplex::simplicityhl::{Arguments, ResolvedType, TemplateProgramWitness, Value, WitnessNameToValueMap, WitnessValues};
use simplex::simplicityhl::num::NonZeroPow2Usize;
use simplex::simplicityhl::types::TypeConstructible;
use simplex::simplicityhl::value::{UIntValue, ValueConstructible};
use simplex::fuzz::{random_arguments, random_witness};

#[derive(Clone)]
pub struct NestedValuesProgram {
    program: Program,
}
impl NestedValuesProgram {
    pub const SOURCE: &'static str = derived_nested_values::NESTED_VALUES_CONTRACT_SOURCE;
    #[must_use]
    pub fn new(arguments: impl Into<Arguments>) -> Self {
        Self {
            program: Program::new(Self::SOURCE, arguments.into()),
        }
    }
    #[must_use]
    pub fn with_taproot_pubkey(mut self, pub_key: XOnlyPublicKey) -> Self {
        self.program = self.program.with_taproot_pubkey(pub_key);
        self
    }
    #[must_use]
    pub fn with_storage_capacity(mut self, capacity: usize) -> Self {
        self.program = self.program.with_storage_capacity(capacity);
        self
    }
    pub fn set_storage_at(&mut self, index: usize, new_value: impl Into<Vec<u8>>) {
        self.program.set_storage_at(index, new_value);
    }
    #[must_use]
    pub fn get_storage_len(&self) -> usize {
        self.program.get_storage_len()
    }
    #[must_use]
    pub fn get_storage(&self) -> &[Vec<u8>] {
        self.program.get_storage()
    }
    #[must_use]
    pub fn get_storage_at(&self, index: usize) -> Vec<u8> {
        self.program.get_storage_at(index)
    }
    #[must_use]
    pub fn get_script_pubkey(&self, network: &ElementsNetwork) -> Script {
        self.program.get_script_pubkey(network)
    }
    #[must_use]
    pub fn get_script_hash(&self, network: &ElementsNetwork) -> [u8; 32] {
        self.program.get_script_hash(network)
    }
}
impl AsRef<Program> for NestedValuesProgram {
    fn as_ref(&self) -> &Program {
        &self.program
    }
}
impl AsMut<Program> for NestedValuesProgram {
    fn as_mut(&mut self) -> &mut Program {
        &mut self.program
    }
}

include_simf!("../../../../crates/simplex/tests/bindings/nested_values.simf", target = "elements");

fn main() -> Result<(), String> {
    let _ = test_e2e_behaviour()?;
    let _ = test_default()?;
    let _ = test_e2e_random_behaviour()?;
    let _ = test_wrong_list_bound()?;

    Ok(())
}

fn test_e2e_behaviour() -> Result<(), String> {
    let original_witness = derived_nested_values::NestedValuesWitness::default();

    let witness_values = (&original_witness).into();
    let recovered_witness = derived_nested_values::NestedValuesWitness::from_witness(&witness_values)?;
    assert_eq!(original_witness, recovered_witness);

    let original_arguments = derived_nested_values::NestedValuesArguments::default();

    let arguments_values = (&original_arguments).into();
    let recovered_arguments = derived_nested_values::NestedValuesArguments::from_arguments(&arguments_values)?;
    assert_eq!(original_arguments, recovered_arguments);

    Ok(())
}

fn test_default() -> Result<(), String> {
    assert_eq!(
        derived_nested_values::NestedValuesWitness::default(),
        derived_nested_values::NestedValuesWitness::default()
    );
    assert_eq!(
        derived_nested_values::NestedValuesArguments::default(),
        derived_nested_values::NestedValuesArguments::default()
    );
    Ok(())
}

fn test_e2e_random_behaviour() -> Result<(), String> {
    for seed in 0..32 {
        use simplex::rand::{rngs::StdRng, SeedableRng};

        let mut rng = StdRng::seed_from_u64(seed);

        let witness_values = random_witness::<NestedValuesProgram, _>(&mut rng);
        let witness = derived_nested_values::NestedValuesWitness::from_witness(&witness_values)?;
        assert_eq!(witness_values, WitnessValues::from(&witness));

        let arguments_values = random_arguments::<NestedValuesProgram, _>(&mut rng);
        let arguments = derived_nested_values::NestedValuesArguments::from_arguments(&arguments_values)?;
        assert_eq!(arguments_values, Arguments::from(&arguments));
    }

    Ok(())
}

fn test_wrong_list_bound() -> Result<(), String> {
    let witness = WitnessValues::from(&derived_nested_values::NestedValuesWitness::default());
    let mut values: std::collections::HashMap<_, _> =
        witness.iter().map(|(name, value)| (name.clone(), value.clone())).collect();

    // `BOUND` is declared `List<u4, 4>`, but this list is bounded by 8
    let elements = (0..5).map(|i| Value::from(UIntValue::u4(i).unwrap()));
    let bound = NonZeroPow2Usize::new(8).unwrap();
    values.insert(
        TemplateProgramWitness::witness_from_str("BOUND"),
        Value::list(elements, ResolvedType::u4(), bound),
    );

    assert!(derived_nested_values::NestedValuesWitness::from_witness(&WitnessValues::from_map(values)).is_err());

    Ok(())
}
