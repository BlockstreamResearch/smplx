use std::str::FromStr;

use simplicityhl::simplicity::bitcoin::{Network, NetworkKind};

use crate::provider::NetworkConvertError;

/// The Bitcoin network a program, signer or provider works on. It determines the address format.
///
/// `FromStr` accepts `"BitcoinRegtest"` and `"BitcoinSignet"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitcoinNetwork {
    /// A local regtest node, with `bcrt1` addresses.
    Regtest,
    /// The public Simplicity signet, with `tb1` addresses. Its Esplora API is at
    /// <https://signet.simplicity-lang.org/explorer/api>.
    Signet,
}

impl From<BitcoinNetwork> for Network {
    fn from(value: BitcoinNetwork) -> Self {
        match value {
            BitcoinNetwork::Regtest => Network::Regtest,
            BitcoinNetwork::Signet => Network::Signet,
        }
    }
}

impl From<BitcoinNetwork> for NetworkKind {
    fn from(_: BitcoinNetwork) -> Self {
        NetworkKind::Test
    }
}

impl FromStr for BitcoinNetwork {
    type Err = NetworkConvertError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "BitcoinRegtest" => Ok(BitcoinNetwork::Regtest),
            "BitcoinSignet" => Ok(BitcoinNetwork::Signet),
            other => Err(NetworkConvertError::BadNetworkName(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_names_parse() {
        assert_eq!(
            BitcoinNetwork::from_str("BitcoinRegtest").unwrap(),
            BitcoinNetwork::Regtest
        );
        assert_eq!(
            BitcoinNetwork::from_str("BitcoinSignet").unwrap(),
            BitcoinNetwork::Signet
        );
        assert!(BitcoinNetwork::from_str("ElementsRegtest").is_err());

        assert_eq!(Network::from(BitcoinNetwork::Regtest), Network::Regtest);
        assert_eq!(Network::from(BitcoinNetwork::Signet), Network::Signet);
    }
}
