//! The `solc --standard-json` input settings.

pub mod debug;
pub mod libraries;
pub mod metadata;
pub mod metadata_hash;
pub mod optimizer;
pub mod polkavm;
pub mod revert_strings;
pub mod selection;
#[cfg(feature = "resolc")]
pub mod warning;

use serde::Deserialize;
use serde::Serialize;

use self::debug::Debug;
use self::libraries::Libraries;
use self::metadata::Metadata;
use self::optimizer::Optimizer;
use self::polkavm::PolkaVM;
use self::selection::Selection;
#[cfg(feature = "resolc")]
use self::warning::Warning;

/// The `solc --standard-json` input settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The target EVM version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evm_version: Option<revive_common::EVMVersion>,
    /// Whether to enable the experimental solc features.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub experimental: Option<bool>,
    /// The linker library addresses.
    #[serde(default, skip_serializing_if = "Libraries::is_empty")]
    pub libraries: Libraries,
    /// The list of remappings, in the order given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remappings: Vec<String>,
    /// The output selection filters.
    #[serde(default)]
    pub output_selection: Selection,
    /// Whether to compile via IR. Only for testing with solc >=0.8.13.
    #[serde(
        rename = "viaIR",
        skip_serializing_if = "Option::is_none",
        skip_deserializing
    )]
    pub via_ir: Option<bool>,
    /// The optimizer settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub optimizer: Option<Optimizer>,
    /// The metadata settings.
    #[serde(default)]
    pub metadata: Metadata,
    /// The debugging settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<Debug>,
    /// The resolc custom PolkaVM settings.
    #[serde(default, skip_serializing)]
    pub polkavm: PolkaVM,

    /// The suppressed warnings.
    #[cfg(feature = "resolc")]
    #[serde(default, skip_serializing)]
    pub suppressed_warnings: Vec<self::warning::Warning>,

    /// The extra LLVM arguments.
    #[cfg(feature = "resolc")]
    #[serde(default, alias = "LLVMOptions", skip_serializing)]
    pub llvm_arguments: Vec<String>,

    /// Whether to enable the missing libraries detection mode.
    /// Deprecated in favor of post-compile-time linking.
    #[serde(default, rename = "detectMissingLibraries", skip_serializing)]
    pub detect_missing_libraries: bool,
}

#[cfg(feature = "resolc")]
impl Settings {
    /// A shortcut constructor.
    pub fn new(
        evm_version: Option<revive_common::EVMVersion>,
        libraries: Libraries,
        remappings: Vec<String>,
        output_selection: Selection,
        optimizer: Optimizer,
        metadata: Metadata,
        debug: Option<Debug>,
        polkavm: PolkaVM,
        suppressed_warnings: Vec<Warning>,
        llvm_arguments: Vec<String>,
        detect_missing_libraries: bool,
    ) -> Self {
        Self {
            evm_version,
            experimental: None,
            libraries,
            remappings,
            output_selection,
            optimizer: Some(optimizer),
            metadata,
            via_ir: Some(true),
            debug,
            polkavm,
            suppressed_warnings,
            llvm_arguments,
            detect_missing_libraries,
        }
    }

    /// Extends the output selection with another one.
    pub fn extend_selection(&mut self, selection: Selection) {
        self.output_selection.extend(selection);
    }

    /// Returns flags that are going to be automatically added by the compiler,
    /// but were not explicitly requested by the user.
    ///
    /// Afterwards, the flags are used to prune JSON output before returning it.
    pub fn selection_to_prune(&self) -> Selection {
        self.output_selection.selection_to_prune()
    }

    /// Removes unneeded selections.
    pub fn retain_output_selection(&mut self) {
        self.output_selection.retain();
    }
}
