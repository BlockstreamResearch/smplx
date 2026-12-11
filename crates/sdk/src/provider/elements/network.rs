use std::str::FromStr;
use std::sync::LazyLock;

use simplicityhl::elements::{AddressParams, AssetId, BlockHash};

use elements_miniscript::bitcoin::NetworkKind;

use crate::provider::NetworkConvertError;

/// Policy `AssetId` (hex, BE) for Liquid mainnet.
const LIQUID_POLICY_ASSET_STR: &str = "6f0279e9ed041c3d710a9f57d0c02928416460c4b722ae3457a11eec381c526d";

/// Policy `AssetId` (hex, BE) for Liquid testnet.
const LIQUID_TESTNET_POLICY_ASSET_STR: &str = "144c654344aa716d6f3abcc1ca90e5641e4e2a7f633bc09fe3baf64585819a49";

/// Policy `AssetId` (hex, BE) for Elements regtest.
const LIQUID_DEFAULT_REGTEST_ASSET_STR: &str = "5ac9f65c0efcc4775e0baec4ec03abdde22473cd3cf33c0419ca290e0751b225";

/// The policy `AssetId` of Liquid mainnet.
pub static LIQUID_POLICY_ASSET: LazyLock<AssetId> =
    LazyLock::new(|| AssetId::from_str(LIQUID_POLICY_ASSET_STR).expect("the policy asset constant parses"));

/// The policy `AssetId` of Liquid testnet.
pub static LIQUID_TESTNET_POLICY_ASSET: LazyLock<AssetId> =
    LazyLock::new(|| AssetId::from_str(LIQUID_TESTNET_POLICY_ASSET_STR).expect("the policy asset constant parses"));

/// The default policy `AssetId` of Elements regtest.
pub static LIQUID_REGTEST_POLICY_ASSET: LazyLock<AssetId> =
    LazyLock::new(|| AssetId::from_str(LIQUID_DEFAULT_REGTEST_ASSET_STR).expect("the regtest asset constant parses"));

/// The genesis block hash for Liquid mainnet.
pub static LIQUID_MAINNET_GENESIS: LazyLock<BlockHash> = LazyLock::new(|| {
    BlockHash::from_byte_array([
        0x03, 0x60, 0x20, 0x8a, 0x88, 0x96, 0x92, 0x37, 0x2c, 0x8d, 0x68, 0xb0, 0x84, 0xa6, 0x2e, 0xfd, 0xf6, 0x0e,
        0xa1, 0xa3, 0x59, 0xa0, 0x4c, 0x94, 0xb2, 0x0d, 0x22, 0x36, 0x58, 0x27, 0x66, 0x14,
    ])
});

/// The genesis block hash for Liquid testnet.
pub static LIQUID_TESTNET_GENESIS: LazyLock<BlockHash> = LazyLock::new(|| {
    BlockHash::from_byte_array([
        0xc1, 0xb1, 0x6a, 0xe2, 0x4f, 0x24, 0x23, 0xae, 0xa2, 0xea, 0x34, 0x55, 0x22, 0x92, 0x79, 0x3b, 0x5b, 0x5e,
        0x82, 0x99, 0x9a, 0x1e, 0xed, 0x81, 0xd5, 0x6a, 0xee, 0x52, 0x8e, 0xda, 0x71, 0xa7,
    ])
});

/// The genesis block hash for Elements regtest environments.
pub static LIQUID_REGTEST_GENESIS: LazyLock<BlockHash> = LazyLock::new(|| {
    BlockHash::from_byte_array([
        0x21, 0xca, 0xb1, 0xe5, 0xda, 0x47, 0x18, 0xea, 0x14, 0x0d, 0x97, 0x16, 0x93, 0x17, 0x02, 0x42, 0x2f, 0x0e,
        0x6a, 0xd9, 0x15, 0xc8, 0xd9, 0xb5, 0x83, 0xca, 0xc2, 0x70, 0x6b, 0x2a, 0x90, 0x00,
    ])
});

/// The network a program, signer or provider works on. It determines the policy asset, the
/// genesis block hash that Simplicity's `sighash_all` commits to, and the address format.
///
/// `FromStr` accepts `"Liquid"`, `"LiquidTestnet"` and `"ElementsRegtest"`, which gives
/// [`ElementsNetwork::default_regtest`]. Construct `ElementsCustom` directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ElementsNetwork {
    /// Liquid mainnet.
    Liquid,
    /// Liquid testnet.
    LiquidTestnet,
    /// Local Elements Regtest environment.
    ElementsRegtest {
        /// Regtest mode `AssetId`, which is used as a default policy asset locally.
        policy_asset: AssetId,
    },
    /// An Elements network with its own policy asset and genesis block hash, such as a regtest
    /// node started with non-default chain parameters.
    ElementsCustom {
        /// Custom network policy asset.
        policy_asset: AssetId,
        /// Custom network genesis block hash.
        genesis_hash: BlockHash,
    },
}

impl ElementsNetwork {
    /// Elements regtest with the default policy asset, [`LIQUID_REGTEST_POLICY_ASSET`].
    #[must_use]
    pub fn default_regtest() -> Self {
        Self::ElementsRegtest {
            policy_asset: *LIQUID_REGTEST_POLICY_ASSET,
        }
    }

    /// Returns the policy `AssetId` associated with the current network.
    #[must_use]
    pub fn policy_asset(&self) -> AssetId {
        match self {
            Self::Liquid => *LIQUID_POLICY_ASSET,
            Self::LiquidTestnet => *LIQUID_TESTNET_POLICY_ASSET,
            Self::ElementsRegtest { policy_asset } | Self::ElementsCustom { policy_asset, .. } => *policy_asset,
        }
    }

    /// The network's genesis block hash, which Simplicity's `sighash_all` commits to.
    #[must_use]
    pub fn genesis_block_hash(&self) -> BlockHash {
        match self {
            Self::Liquid => *LIQUID_MAINNET_GENESIS,
            Self::LiquidTestnet => *LIQUID_TESTNET_GENESIS,
            Self::ElementsRegtest { .. } => *LIQUID_REGTEST_GENESIS,
            Self::ElementsCustom { genesis_hash, .. } => *genesis_hash,
        }
    }

    /// Whether this is Liquid mainnet. Only `Liquid` is.
    #[must_use]
    pub fn is_mainnet(&self) -> bool {
        self == &Self::Liquid
    }

    /// The address parameters: Liquid's, Liquid testnet's, or `AddressParams::ELEMENTS` for
    /// regtest and custom networks.
    #[must_use]
    pub const fn address_params(&self) -> &'static AddressParams {
        match self {
            Self::Liquid => &AddressParams::LIQUID,
            Self::LiquidTestnet => &AddressParams::LIQUID_TESTNET,
            Self::ElementsRegtest { .. } | Self::ElementsCustom { .. } => &AddressParams::ELEMENTS,
        }
    }
}

impl From<ElementsNetwork> for NetworkKind {
    fn from(value: ElementsNetwork) -> Self {
        (&value).into()
    }
}

impl From<&ElementsNetwork> for NetworkKind {
    fn from(value: &ElementsNetwork) -> Self {
        if value.is_mainnet() {
            NetworkKind::Main
        } else {
            NetworkKind::Test
        }
    }
}

impl FromStr for ElementsNetwork {
    type Err = NetworkConvertError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "Liquid" => Ok(ElementsNetwork::Liquid),
            "LiquidTestnet" => Ok(ElementsNetwork::LiquidTestnet),
            "ElementsRegtest" => Ok(ElementsNetwork::default_regtest()),
            other => Err(NetworkConvertError::BadNetworkName(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_networks_expose_policy_and_address_metadata() {
        let liquid = ElementsNetwork::Liquid;
        let testnet = ElementsNetwork::LiquidTestnet;
        let regtest = ElementsNetwork::default_regtest();

        assert!(liquid.is_mainnet());
        assert!(!testnet.is_mainnet());
        assert!(!regtest.is_mainnet());

        for (network, asset, genesis, params) in [
            (
                liquid,
                "6f0279e9ed041c3d710a9f57d0c02928416460c4b722ae3457a11eec381c526d",
                "1466275836220db2944ca059a3a10ef6fd2ea684b0688d2c379296888a206003",
                &AddressParams::LIQUID,
            ),
            (
                testnet,
                "144c654344aa716d6f3abcc1ca90e5641e4e2a7f633bc09fe3baf64585819a49",
                "a771da8e52ee6ad581ed1e9a99825e5b3b7992225534eaa2ae23244fe26ab1c1",
                &AddressParams::LIQUID_TESTNET,
            ),
            (
                regtest,
                "5ac9f65c0efcc4775e0baec4ec03abdde22473cd3cf33c0419ca290e0751b225",
                "00902a6b70c2ca83b5d9c815d96a0e2f4202179316970d14ea1847dae5b1ca21",
                &AddressParams::ELEMENTS,
            ),
        ] {
            assert_eq!(network.policy_asset().to_string(), asset);
            assert_eq!(network.genesis_block_hash().to_string(), genesis);
            assert_eq!(network.address_params(), params);
        }

        assert_eq!(NetworkKind::from(liquid), NetworkKind::Main);
        assert_eq!(NetworkKind::from(&testnet), NetworkKind::Test);
        assert_eq!(NetworkKind::from(regtest), NetworkKind::Test);
    }
}
