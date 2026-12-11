//! The tests for running resolc with standard JSON option.

use revive_solc_json_interface::{
    PolkaVMDefaultHeapMemorySize, PolkaVMDefaultStackMemorySize,
    SolcStandardJsonInputSettingsSelectionFileFlag, SolcStandardJsonOutput,
};

use crate::cli_utils::{
    assert_command_success, assert_equal_exit_codes, execute_resolc_with_stdin_input,
    execute_solc_with_stdin_input, PVM_BLOB_START, STANDARD_JSON_ALL_OUTPUTS_PATH,
    STANDARD_JSON_CONTRACTS_PATH, STANDARD_JSON_DEBUG_INFO_DEFAULT_PATH,
    STANDARD_JSON_DEBUG_INFO_EMPTY_PATH, STANDARD_JSON_EMPTY_OPTIMIZER_PATH,
    STANDARD_JSON_EXPERIMENTAL_EVM_VERSION_PATH,
    STANDARD_JSON_FACTORY_DEPENDENCY_LIBRARIES_DETECT_PATH,
    STANDARD_JSON_FACTORY_DEPENDENCY_LIBRARIES_PATH,
    STANDARD_JSON_FACTORY_DEPENDENCY_OUTSIDE_OUTPUT_SELECTION_LIBRARIES_PATH,
    STANDARD_JSON_FACTORY_DEPENDENCY_OUTSIDE_OUTPUT_SELECTION_PATH,
    STANDARD_JSON_FACTORY_DEPENDENCY_PATH_COLLISION_PATH,
    STANDARD_JSON_HEAP_SIZE_LINKER_FAILURE_PATH, STANDARD_JSON_HEAP_SIZE_OUT_OF_RANGE_PATH,
    STANDARD_JSON_IMMUTABLES_OVER_LIMIT_PATH, STANDARD_JSON_LIBRARY_ESCAPED_PATH,
    STANDARD_JSON_LIBRARY_ESCAPED_PATH_NEWYORK, STANDARD_JSON_LIBRARY_ESCAPED_PATH_UNLINKED,
    STANDARD_JSON_LIBRARY_LINE_BREAK_PATH_UNLINKED, STANDARD_JSON_LIBRARY_NUL_PATH,
    STANDARD_JSON_METADATA_HASH_NONE_PATH, STANDARD_JSON_MIX_ALL_WILDCARD_AND_FILE_SELECTION_PATH,
    STANDARD_JSON_NEWYORK_DISABLED_PATH, STANDARD_JSON_NEWYORK_ENABLED_PATH,
    STANDARD_JSON_NO_EVM_CODEGEN_COMPLEX_PATH, STANDARD_JSON_NO_EVM_CODEGEN_PATH,
    STANDARD_JSON_NO_OPTIMIZER_PATH, STANDARD_JSON_NO_PVM_CODEGEN_PER_FILE_PATH,
    STANDARD_JSON_OPTIMIZER_RUNS_HIGH_PATH, STANDARD_JSON_OPTIMIZER_RUNS_LOW_PATH,
    STANDARD_JSON_PVM_CODEGEN_ALL_WILDCARD_PATH, STANDARD_JSON_PVM_CODEGEN_ONE_FILE_PATH,
    STANDARD_JSON_PVM_CODEGEN_PER_FILE_PATH, STANDARD_JSON_REMAPPINGS_ORDER_PATH,
    STANDARD_JSON_REVERT_STRINGS_DEFAULT_PATH, STANDARD_JSON_REVERT_STRINGS_STRIP_PATH,
    STANDARD_JSON_REVERT_STRINGS_VERBOSE_DEBUG_PATH, STANDARD_JSON_SOURCE_KECCAK256_MATCH_PATH,
    STANDARD_JSON_SOURCE_KECCAK256_MISMATCH_PATH, STANDARD_JSON_SWITCH_MISSING_LIBRARIES_PATH,
    STANDARD_JSON_TRANSIENT_STORAGE_LAYOUT_PATH, STANDARD_JSON_YUL_NEWYORK_DISABLED_PATH,
    STANDARD_JSON_YUL_NEWYORK_ENABLED_PATH, STANDARD_JSON_YUL_NO_PVM_CODEGEN_PATH,
    STANDARD_JSON_YUL_PVM_CODEGEN_PATH, STANDARD_JSON_YUL_REVERT_STRINGS_STRIP_PATH,
};
use crate::tests::cli::metadata::blob_metadata_hash;
use crate::{pipeline_name, ResolcVersion};

const JSON_OPTION: &str = "--standard-json";
const MULTIPLE_MODES_ERROR: &str = "Only one mode is allowed at the same time";
/// The `require` reason literal of the revert strings fixtures as the Yul code spells it.
const REVERT_STRING_LITERAL: &str = r#""too small""#;
const SOURCE_LOCATION_ANNOTATION: &str = "@src";
const TRANSIENT_COUNTER_SOURCE_PATH: &str = "TransientCounter.sol";
const TRANSIENT_COUNTER_CONTRACT_NAME: &str = "TransientCounter";
const SOURCE_HASH_MISMATCH_ERROR: &str = "Mismatch between content and supplied hash";
const OPTIMIZER_RUNS_SOURCE_PATH: &str = "OptimizerRuns.sol";
const OPTIMIZER_RUNS_CONTRACT_NAME: &str = "OptimizerRuns";
const OPTIMIZER_RUNS_LOW: u64 = 1;
const OPTIMIZER_RUNS_HIGH: u64 = 1_000_000;

/// A subset of contracts and sources expected to exist in the JSON output.
struct ExpectedOutput {
    contracts: Vec<ExpectedContract>,
    sources: Vec<ExpectedSource>,
}

/// A contract expected to exist in the JSON output.
struct ExpectedContract {
    /// The file path.
    path: &'static str,
    /// The contract name.
    name: &'static str,
    /// All contract-level fields of the JSON output selection expected to exist,
    /// such as `metadata`, `irOptimized`, etc. If `evm.bytecode` was requested,
    /// both `evm` and `evm.bytecode` should be expected.
    fields: Vec<&'static str>,
}

/// A source expected to exist in the JSON output.
struct ExpectedSource {
    /// The file path.
    path: &'static str,
    /// All file-level fields of the JSON output selection expected to exist,
    /// such as `ast`, as well as the `id` field.
    fields: Vec<&'static str>,
}

/// Asserts that the `expected` subset of contracts and sources match the ones in the `actual` output.
/// If expected sources or contracts are empty, asserts that the respective actual output is also empty.
fn assert_output_matches(actual: &SolcStandardJsonOutput, expected: &ExpectedOutput) {
    assert_sources_output_matches(actual, expected);
    assert_contracts_output_matches(actual, expected);
}

/// Asserts that the `expected` subset of sources match the ones in the `actual` output.
/// If expected sources is empty, asserts that the actual output is also empty.
fn assert_sources_output_matches(actual: &SolcStandardJsonOutput, expected: &ExpectedOutput) {
    if expected.sources.is_empty() {
        assert!(actual.sources.is_empty(), "sources should not be populated");
        return;
    }

    assert!(
        actual.sources.len() >= expected.sources.len(),
        "at least {} sources should be populated",
        expected.sources.len()
    );

    for expected_source in &expected.sources {
        let actual_source = actual
            .sources
            .get(expected_source.path)
            .unwrap_or_else(|| panic!("the file `{}` should exist", expected_source.path));
        let actual_source_json = serde_json::to_value(actual_source).unwrap();

        // Verify that every expected output exists.
        for field in &expected_source.fields {
            assert!(
                actual_source_json.get(field).is_some(),
                "the `{field}` for the file `{}` should be generated",
                expected_source.path
            );
        }

        // Verify that every unexpected output is omitted.
        let all_fields = &["id", "ast"];
        for field in all_fields {
            if !expected_source.fields.contains(field) {
                assert!(
                    actual_source_json.get(field).is_none(),
                    "the `{field}` for the file `{}` should not be generated",
                    expected_source.path
                );
            }
        }
    }
}

/// Asserts that the `expected` subset of contracts match the ones in the `actual` output.
/// If expected contracts is empty, asserts that the actual output is also empty.
fn assert_contracts_output_matches(actual: &SolcStandardJsonOutput, expected: &ExpectedOutput) {
    if expected.contracts.is_empty() {
        assert!(
            actual.contracts.is_empty(),
            "contracts should not be populated"
        );
        return;
    }

    assert!(
        actual.contracts.len() >= expected.contracts.len(),
        "at least {} contracts should be populated",
        expected.contracts.len()
    );

    for expected_contract in &expected.contracts {
        let actual_contract = actual
            .contracts
            .get(expected_contract.path)
            .unwrap_or_else(|| panic!("the file `{}` should exist", expected_contract.path))
            .get(expected_contract.name)
            .unwrap_or_else(|| {
                panic!(
                    "the contract `{}` in file `{}` should exist",
                    expected_contract.name, expected_contract.path
                )
            });
        let actual_contract_json = serde_json::to_value(actual_contract).unwrap();

        // Verify that every expected output exists (e.g. `evm.bytecode`).
        for field in &expected_contract.fields {
            let mut parts = field.split('.');
            let (parent_field, child_field) = (parts.next().unwrap(), parts.next());
            let parent_output = actual_contract_json.get(parent_field);

            assert!(
                parent_output.is_some(),
                "the `{parent_field}` for the contract `{}` should be generated",
                expected_contract.name,
            );
            if let Some(child_field) = child_field {
                assert!(
                    parent_output.unwrap().get(child_field).is_some(),
                    "the `{field}` for the contract `{}` should be generated",
                    expected_contract.name,
                );
            }
        }

        // Verify that every unexpected output is omitted.
        for flag in SolcStandardJsonInputSettingsSelectionFileFlag::all() {
            let field = serde_json::to_string(flag)
                .unwrap()
                .trim_matches('"')
                .to_owned();
            if !expected_contract.fields.contains(&field.as_str()) {
                let mut parts = field.split('.');
                let (parent_field, child_field) = (parts.next().unwrap(), parts.next());
                let parent_output = actual_contract_json.get(parent_field);

                if let Some(child_field) = child_field {
                    assert!(
                        parent_output.is_none_or(|p| p.get(child_field).is_none()),
                        "the `{field}` for the contract `{}` should not be generated",
                        expected_contract.name,
                    );
                } else {
                    assert!(
                        parent_output.is_none(),
                        "the `{parent_field}` for the contract `{}` should not be generated",
                        expected_contract.name,
                    );
                }
            }
        }
    }
}

/// Asserts that the standard JSON output has at least one error with the given `error_message`.
fn assert_standard_json_errors_contain(output: &SolcStandardJsonOutput, error_message: &str) {
    assert!(
        output
            .errors
            .iter()
            .any(|error| error.is_error() && error.message.contains(error_message)),
        "the standard JSON output should contain the error message `{error_message}`"
    );
}

/// Asserts that the standard JSON output has no errors with severity `error`.
fn assert_no_errors(output: &SolcStandardJsonOutput) {
    let mut has_errors = false;
    for error in output.errors.iter().filter(|error| error.is_error()) {
        eprintln!(
            "ERROR in {}: {}",
            error
                .source_location
                .as_ref()
                .map(|l| l.file.as_str())
                .unwrap_or("unknown"),
            error.message,
        );
        has_errors = true;
    }
    assert!(
        !has_errors,
        "the standard JSON output should not contain errors"
    );
}

/// Converts valid JSON text to `SolcStandardJsonOutput`.
fn to_solc_standard_json_output(json_text: &str) -> SolcStandardJsonOutput {
    serde_json::from_str(json_text).unwrap()
}

#[test]
fn runs_with_valid_input_file() {
    let arguments = &[JSON_OPTION];
    let resolc_result = execute_resolc_with_stdin_input(arguments, STANDARD_JSON_CONTRACTS_PATH);
    assert_command_success(&resolc_result, "Providing a valid input file to stdin");

    let resolc_output = to_solc_standard_json_output(&resolc_result.stdout);
    assert_no_errors(&resolc_output);

    assert!(
        resolc_result.stdout.contains("contracts"),
        "Expected the output to contain a `contracts` field."
    );

    let solc_result = execute_solc_with_stdin_input(arguments, STANDARD_JSON_CONTRACTS_PATH);
    assert_equal_exit_codes(&solc_result, &resolc_result);
}

#[test]
fn no_evm_codegen_requested() {
    let result = execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NO_EVM_CODEGEN_PATH);
    assert_command_success(&result, "EVM codegen std json input fixture should build");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);
}

/// A variant with more complex contracts.
///
/// The fixture is from a real project known to trigger the "Stack too deep" error.
///
/// The test ensures we set the right flags when requesting the Yul IR from solc:
/// no EVM codegen should be involved.
#[test]
fn no_evm_codegen_requested_complex() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NO_EVM_CODEGEN_COMPLEX_PATH);
    assert_command_success(
        &result,
        "the EVM codegen std json complext input fixture should build fine",
    );

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);
}

#[test]
fn all_outputs_requested() {
    let result = execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_ALL_OUTPUTS_PATH);
    assert_command_success(&result, "the all output std JSON input fixture");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let expected_contract_fields = &[
        "abi",
        "metadata",
        "devdoc",
        "userdoc",
        "storageLayout",
        "irOptimized",
        "ir",
        "evm",
        "evm.methodIdentifiers",
        "evm.bytecode",
        "evm.deployedBytecode",
        "evm.assembly",
    ];
    let expected = ExpectedOutput {
        contracts: vec![
            ExpectedContract {
                path: "src/Counter.sol",
                name: "Counter",
                fields: expected_contract_fields.into(),
            },
            ExpectedContract {
                path: "script/Counter.s.sol",
                name: "CounterScript",
                fields: expected_contract_fields.into(),
            },
            ExpectedContract {
                path: "lib/forge-std/src/mocks/MockERC20.sol",
                name: "MockERC20",
                fields: expected_contract_fields.into(),
            },
        ],
        sources: vec![
            ExpectedSource {
                path: "src/Counter.sol",
                fields: vec!["id", "ast"],
            },
            ExpectedSource {
                path: "script/Counter.s.sol",
                fields: vec!["id", "ast"],
            },
            ExpectedSource {
                path: "lib/forge-std/src/mocks/MockERC20.sol",
                fields: vec!["id", "ast"],
            },
        ],
    };
    assert_output_matches(&output, &expected);
}

#[test]
fn pvm_codegen_requested() {
    let files = &[
        STANDARD_JSON_PVM_CODEGEN_ALL_WILDCARD_PATH,
        STANDARD_JSON_PVM_CODEGEN_PER_FILE_PATH,
        STANDARD_JSON_PVM_CODEGEN_ONE_FILE_PATH,
    ];

    for file in files {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], file);
        assert_command_success(&result, &format!("the `{file}` input fixture"));

        let output = to_solc_standard_json_output(&result.stdout);
        assert_no_errors(&output);

        let requests_codegen_for_one_file = *file == STANDARD_JSON_PVM_CODEGEN_ONE_FILE_PATH;
        let expected_contract_fields_with_codegen = &[
            "abi",
            "metadata",
            "evm",
            "evm.bytecode",
            "evm.methodIdentifiers",
        ];
        let expected_contract_fields_without_codegen =
            &["abi", "metadata", "evm", "evm.methodIdentifiers"];

        let expected = ExpectedOutput {
            contracts: vec![
                ExpectedContract {
                    path: "src/common/GasService.sol",
                    name: "GasService",
                    // This is the contract expected to have codegen for all files tested here.
                    fields: expected_contract_fields_with_codegen.into(),
                },
                ExpectedContract {
                    path: "src/common/Gateway.sol",
                    name: "Gateway",
                    fields: if requests_codegen_for_one_file {
                        expected_contract_fields_without_codegen.into()
                    } else {
                        expected_contract_fields_with_codegen.into()
                    },
                },
                ExpectedContract {
                    path: "src/common/MessageDispatcher.sol",
                    name: "MessageDispatcher",
                    fields: if requests_codegen_for_one_file {
                        expected_contract_fields_without_codegen.into()
                    } else {
                        expected_contract_fields_with_codegen.into()
                    },
                },
            ],
            sources: vec![
                ExpectedSource {
                    path: "src/common/GasService.sol",
                    fields: vec!["id"],
                },
                ExpectedSource {
                    path: "src/common/Gateway.sol",
                    fields: vec!["id"],
                },
                ExpectedSource {
                    path: "src/common/MessageDispatcher.sol",
                    fields: vec!["id"],
                },
            ],
        };
        assert_output_matches(&output, &expected);
    }
}

#[test]
fn no_pvm_codegen_requested() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NO_PVM_CODEGEN_PER_FILE_PATH);
    assert_command_success(
        &result,
        "the no PVM codegen std JSON per file input fixture",
    );

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let expected = ExpectedOutput {
        contracts: vec![
            ExpectedContract {
                path: "src/common/GasService.sol",
                name: "GasService",
                fields: vec!["abi", "evm", "evm.methodIdentifiers", "metadata"],
            },
            ExpectedContract {
                path: "src/common/Gateway.sol",
                name: "Gateway",
                fields: vec!["abi", "evm", "evm.methodIdentifiers", "metadata"],
            },
            ExpectedContract {
                path: "src/common/MessageDispatcher.sol",
                name: "MessageDispatcher",
                fields: vec!["abi", "evm", "evm.methodIdentifiers", "metadata"],
            },
        ],
        sources: vec![
            ExpectedSource {
                path: "src/common/GasService.sol",
                fields: vec!["id"],
            },
            ExpectedSource {
                path: "src/common/Gateway.sol",
                fields: vec!["id"],
            },
            ExpectedSource {
                path: "src/common/MessageDispatcher.sol",
                fields: vec!["id"],
            },
        ],
    };
    assert_output_matches(&output, &expected);
}

#[test]
fn yul_pvm_codegen_requested() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_YUL_PVM_CODEGEN_PATH);
    assert_command_success(&result, "the PVM codegen from Yul std JSON input fixture");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let expected = ExpectedOutput {
        contracts: vec![ExpectedContract {
            path: "Test",
            name: "Return",
            fields: vec![
                "evm",
                "evm.bytecode",
                "evm.deployedBytecode",
                "evm.assembly",
            ],
        }],
        sources: vec![],
    };
    assert_output_matches(&output, &expected);
}

#[test]
fn yul_no_pvm_codegen_requested() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_YUL_NO_PVM_CODEGEN_PATH);
    assert_command_success(
        &result,
        "the no PVM codegen from Yul std JSON input fixture",
    );

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let expected = ExpectedOutput {
        contracts: vec![],
        sources: vec![],
    };
    assert_output_matches(&output, &expected);
}

#[test]
fn mixes_all_wildcard_and_individual_file_selection() {
    let file = STANDARD_JSON_MIX_ALL_WILDCARD_AND_FILE_SELECTION_PATH;
    let result = execute_resolc_with_stdin_input(&[JSON_OPTION], file);
    assert_command_success(&result, &format!("the `{file}` input fixture"));

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let expected_contract_fields_all = &["evm", "evm.bytecode"];
    let expected = ExpectedOutput {
        contracts: vec![
            ExpectedContract {
                path: "a.sol",
                name: "A",
                fields: [&expected_contract_fields_all[..], &["abi"]].concat(),
            },
            ExpectedContract {
                path: "b.sol",
                name: "B",
                fields: expected_contract_fields_all.into(),
            },
            ExpectedContract {
                path: "c.sol",
                name: "C",
                fields: [&expected_contract_fields_all[..], &["metadata"]].concat(),
            },
        ],
        sources: vec![
            ExpectedSource {
                path: "a.sol",
                fields: vec!["id", "ast"],
            },
            ExpectedSource {
                path: "b.sol",
                fields: vec!["id", "ast"],
            },
            ExpectedSource {
                path: "c.sol",
                fields: vec!["id", "ast"],
            },
        ],
    };
    assert_output_matches(&output, &expected);
}

#[test]
fn invalid_extra_arguments() {
    struct TestCase<'a> {
        arguments: Vec<&'a str>,
        error_message: &'static str,
    }

    let default_heap_size_string = PolkaVMDefaultHeapMemorySize.to_string();
    let default_stack_size_string = PolkaVMDefaultStackMemorySize.to_string();

    let cases = vec![
        TestCase {
            arguments: vec![JSON_OPTION, "--heap-size", &default_heap_size_string],
            error_message:
                "Heap size must be specified in standard JSON input polkavm memory settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--stack-size", &default_stack_size_string],
            error_message:
                "Stack size must be specified in standard JSON input polkavm memory settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--optimization", "z"],
            error_message: "LLVM optimizations must be specified in standard JSON input settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "-Oz"],
            error_message: "LLVM optimizations must be specified in standard JSON input settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--metadata-hash", "ipfs"],
            error_message:
                "`ipfs` metadata hash type is not supported. Please use `keccak256` instead",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--metadata-hash", "keccak256"],
            error_message: "Metadata hash mode must be specified in standard JSON input settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--asm"],
            error_message: "Cannot output assembly or binary outside of JSON in standard JSON mode",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--bin"],
            error_message: "Cannot output assembly or binary outside of JSON in standard JSON mode",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--libraries", "myLib=0x0000"],
            error_message: "Libraries must be passed via standard JSON input",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--evm-version", "osaka"],
            error_message: "EVM version must be passed via standard JSON input",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--revert-strings", "strip"],
            error_message:
                "Revert strings mode must be specified in standard JSON input debug settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--output-dir", "tmp"],
            error_message: "Output directory cannot be used in standard JSON mode",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--overwrite"],
            error_message: "Overwriting flag cannot be used in standard JSON mode",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--disable-solc-optimizer"],
            error_message:
                "Disabling the solc optimizer must be specified in standard JSON input settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "-g"],
            error_message: "Debug info must be requested in standard JSON input polkavm settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--llvm-arg=-riscv"],
            error_message:
                "LLVM arguments must be configured in standard JSON input polkavm settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--newyork"],
            error_message:
                "The newyork IR pipeline must be enabled in standard JSON input polkavm settings",
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--yul"],
            error_message: MULTIPLE_MODES_ERROR,
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--link"],
            error_message: MULTIPLE_MODES_ERROR,
        },
        TestCase {
            arguments: vec![JSON_OPTION, "--combined-json", "abi"],
            error_message: MULTIPLE_MODES_ERROR,
        },
    ];

    for case in cases {
        let result = execute_resolc_with_stdin_input(&case.arguments, STANDARD_JSON_CONTRACTS_PATH);
        let output = to_solc_standard_json_output(&result.stdout);
        assert_standard_json_errors_contain(&output, case.error_message);
    }
}

/// Immutable data above 4096 bytes is reported in the standard JSON `errors`.
#[test]
fn immutables_over_limit_error() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_IMMUTABLES_OVER_LIMIT_PATH);
    let output = to_solc_standard_json_output(&result.stdout);
    assert_standard_json_errors_contain(
        &output,
        "immutable data size of 4128 bytes exceeds the limit of 4096 bytes",
    );
}

/// Extracts the hex PVM bytecode object of `path`/`name` from a standard JSON output.
fn bytecode_object(output: &SolcStandardJsonOutput, path: &str, name: &str) -> String {
    let contract = output
        .contracts
        .get(path)
        .and_then(|file| file.get(name))
        .unwrap_or_else(|| panic!("the contract `{name}` in `{path}` should exist"));
    serde_json::to_value(contract)
        .unwrap()
        .get("evm")
        .and_then(|evm| evm.get("bytecode"))
        .and_then(|bytecode| bytecode.get("object"))
        .and_then(|object| object.as_str())
        .expect("the bytecode object should be present")
        .to_owned()
}

/// A library in a source file whose path solc escapes gets linked.
#[test]
fn links_library_with_escaped_path() {
    for path in [
        STANDARD_JSON_LIBRARY_ESCAPED_PATH,
        STANDARD_JSON_LIBRARY_ESCAPED_PATH_NEWYORK,
    ] {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], path);
        assert_command_success(&result, path);

        assert_no_errors(&to_solc_standard_json_output(&result.stdout));

        let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
        let contract = &output["contracts"]["ü.sol"]["C"];
        assert_eq!(contract["objectFormat"], "PVM", "{path}");
        assert_eq!(
            contract["missingLibraries"],
            serde_json::json!([]),
            "{path}"
        );
    }
}

/// A missing library in a source file whose path solc escapes is reported unescaped.
#[test]
fn reports_missing_library_with_escaped_path() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_LIBRARY_ESCAPED_PATH_UNLINKED,
    );
    assert_command_success(&result, "The unlinked escaped path input");

    assert_no_errors(&to_solc_standard_json_output(&result.stdout));

    let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
    let contract = &output["contracts"]["ü.sol"]["C"];
    assert_eq!(contract["objectFormat"], "ELF");
    assert_eq!(contract["missingLibraries"], serde_json::json!(["ü.sol:L"]));
}

/// A missing library in a source file whose path contains a line break stays unlinked
/// instead of failing to link.
#[test]
fn reports_missing_library_with_line_break_in_path() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_LIBRARY_LINE_BREAK_PATH_UNLINKED,
    );
    assert_command_success(&result, "The unlinked line break path input");

    assert_no_errors(&to_solc_standard_json_output(&result.stdout));

    let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
    let contract = &output["contracts"]["a\nb.sol"]["C"];
    assert_eq!(contract["objectFormat"], "ELF");
    assert_eq!(
        contract["missingLibraries"],
        serde_json::json!(["a\nb.sol:L"])
    );
}

/// Libraries whose paths only differ after a NUL get distinct linker symbols, so the
/// address of one is not linked into a contract calling the other.
#[test]
fn keeps_libraries_with_nul_in_path_apart() {
    let result = execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_LIBRARY_NUL_PATH);
    assert_command_success(&result, "The NUL path input");

    assert_no_errors(&to_solc_standard_json_output(&result.stdout));

    let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
    let linked = &output["contracts"]["x1.sol"]["X1"];
    assert_eq!(linked["objectFormat"], "PVM");
    assert_eq!(linked["missingLibraries"], serde_json::json!([]));

    let unlinked = &output["contracts"]["x2.sol"]["X2"];
    assert_eq!(unlinked["objectFormat"], "ELF");
    assert_eq!(
        unlinked["missingLibraries"],
        serde_json::json!(["a\0c.sol:L"])
    );
}

/// Extracts the optimized Yul IR of `path`/`name` from a standard JSON output.
fn ir_optimized(output: &SolcStandardJsonOutput, path: &str, name: &str) -> String {
    let contract = output
        .contracts
        .get(path)
        .and_then(|file| file.get(name))
        .unwrap_or_else(|| panic!("the contract `{name}` in `{path}` should exist"));
    assert!(
        !contract.ir_optimized.is_empty(),
        "the optimized Yul IR should be present"
    );
    contract.ir_optimized.to_owned()
}

/// The `settings.polkavm.newyork` standard JSON input field selects the newyork
/// pipeline: for the same source it yields different bytecode than the stock
/// pipeline, and the field is off by default (the disabled fixture omits it).
#[test]
fn pvm_codegen_newyork_input_setting() {
    let enabled =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NEWYORK_ENABLED_PATH);
    assert_command_success(
        &enabled,
        "the newyork-enabled standard JSON input should build",
    );
    let disabled =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NEWYORK_DISABLED_PATH);
    assert_command_success(&disabled, "the stock standard JSON input should build");

    let enabled_output = to_solc_standard_json_output(&enabled.stdout);
    let disabled_output = to_solc_standard_json_output(&disabled.stdout);
    assert_no_errors(&enabled_output);
    assert_no_errors(&disabled_output);

    assert_ne!(
        bytecode_object(&enabled_output, "C.sol", "C"),
        bytecode_object(&disabled_output, "C.sol", "C"),
        "settings.polkavm.newyork should select a different pipeline than the default"
    );
}

/// `settings.polkavm.newyork` also selects the newyork pipeline for `"language": "Yul"`
/// standard JSON input: the same Yul source yields different bytecode than the stock pipeline.
#[test]
fn pvm_codegen_newyork_yul_input() {
    let enabled =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_YUL_NEWYORK_ENABLED_PATH);
    assert_command_success(
        &enabled,
        "the newyork-enabled Yul standard JSON input should build",
    );
    let disabled =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_YUL_NEWYORK_DISABLED_PATH);
    assert_command_success(&disabled, "the stock Yul standard JSON input should build");

    let enabled_output = to_solc_standard_json_output(&enabled.stdout);
    let disabled_output = to_solc_standard_json_output(&disabled.stdout);
    assert_no_errors(&enabled_output);
    assert_no_errors(&disabled_output);

    assert_ne!(
        bytecode_object(&enabled_output, "Test", "Test"),
        bytecode_object(&disabled_output, "Test", "Test"),
        "settings.polkavm.newyork should select a different pipeline for Yul input"
    );
}

#[test]
fn populates_output_metadata_fields() {
    for (path, use_newyork) in [
        (STANDARD_JSON_CONTRACTS_PATH, false),
        (STANDARD_JSON_NEWYORK_ENABLED_PATH, true),
        (STANDARD_JSON_NEWYORK_DISABLED_PATH, false),
    ] {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], path);
        assert_command_success(&result, "Compiling with standard JSON");

        let output = to_solc_standard_json_output(&result.stdout);
        assert_no_errors(&output);

        assert_eq!(
            output.revive_version.as_deref(),
            Some(ResolcVersion::default().long.as_str()),
            "Standard JSON output for `{path}` should populate `revive_version`"
        );
        assert_eq!(
            output.resolc_pipeline.as_deref(),
            Some(pipeline_name(use_newyork)),
            "Standard JSON output for `{path}` should report the correct `resolc_pipeline`"
        );
        assert!(
            output.version.is_some(),
            "Standard JSON output for `{path}` should populate `version`"
        );
        assert!(
            output.long_version.is_some(),
            "Standard JSON output for `{path}` should populate `long_version`"
        );
    }
}

/// Missing libraries of a created contract are reported for its creator too.
#[test]
fn missing_libraries_include_factory_dependencies() {
    for path in [
        STANDARD_JSON_FACTORY_DEPENDENCY_LIBRARIES_PATH,
        STANDARD_JSON_FACTORY_DEPENDENCY_LIBRARIES_DETECT_PATH,
    ] {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], path);
        assert_command_success(&result, "Compiling with standard JSON");
        assert_no_errors(&to_solc_standard_json_output(&result.stdout));

        let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
        for name in ["K", "P"] {
            assert_eq!(
                output["contracts"]["Ch.sol"][name]["missingLibraries"],
                serde_json::json!(["Ch.sol:L"]),
                "`{name}` in `{path}` should miss the library `L`"
            );
        }
    }
}

/// A heap size outside the PVM memory map is reported in the standard JSON errors.
#[test]
fn heap_size_out_of_range() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_HEAP_SIZE_OUT_OF_RANGE_PATH);
    assert_command_success(&result, "Providing an out of range heap size");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_standard_json_errors_contain(&output, "do not fit into the PVM memory map");
}

/// A polkavm linker failure is reported in the standard JSON errors.
#[test]
fn heap_size_linker_failure() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_HEAP_SIZE_LINKER_FAILURE_PATH,
    );
    assert_command_success(&result, "Providing a heap size the linker rejects");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_standard_json_errors_contain(&output, "polkavm linker failed");
}

/// A library used only in a switch expression is reported as missing.
#[test]
fn switch_expression_missing_libraries() {
    for arguments in [
        vec![JSON_OPTION],
        vec![JSON_OPTION, "--detect-missing-libraries"],
    ] {
        let result = execute_resolc_with_stdin_input(
            &arguments,
            STANDARD_JSON_SWITCH_MISSING_LIBRARIES_PATH,
        );
        assert_command_success(&result, "the switch missing libraries input fixture");
        assert_no_errors(&to_solc_standard_json_output(&result.stdout));

        let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
        assert_eq!(
            output["contracts"]["sw.sol"]["C"]["missingLibraries"],
            serde_json::json!(["sw.sol:L"]),
            "the library `sw.sol:L` should be reported as missing with arguments {arguments:?}"
        );
    }
}

/// A factory dependency outside the output selection is compiled too.
#[test]
fn factory_dependency_outside_output_selection() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_FACTORY_DEPENDENCY_OUTSIDE_OUTPUT_SELECTION_PATH,
    );
    assert_command_success(
        &result,
        "the factory dependency outside output selection fixture",
    );
    assert_no_errors(&to_solc_standard_json_output(&result.stdout));

    let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
    let factory_dependencies = output["contracts"]["A.sol"]["P"]["factoryDependencies"]
        .as_object()
        .expect("the contract `A.sol:P` should have factory dependencies");
    assert_eq!(factory_dependencies.len(), 1);
    for dependency in factory_dependencies.values() {
        let (path, name) = dependency.as_str().unwrap().split_once(':').unwrap();
        assert!(
            output["contracts"][path][name]["evm"]["bytecode"]["object"]
                .as_str()
                .is_some_and(|bytecode| !bytecode.is_empty()),
            "the dependency `{dependency}` should be compiled"
        );
    }
}

/// Missing libraries of a created contract outside the output selection are reported for its creator.
#[test]
fn factory_dependency_outside_output_selection_missing_libraries() {
    for arguments in [
        vec![JSON_OPTION],
        vec![JSON_OPTION, "--detect-missing-libraries"],
    ] {
        let result = execute_resolc_with_stdin_input(
            &arguments,
            STANDARD_JSON_FACTORY_DEPENDENCY_OUTSIDE_OUTPUT_SELECTION_LIBRARIES_PATH,
        );
        assert_command_success(
            &result,
            "the factory dependency outside output selection libraries fixture",
        );
        assert_no_errors(&to_solc_standard_json_output(&result.stdout));

        let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
        assert_eq!(
            output["contracts"]["A.sol"]["P"]["missingLibraries"],
            serde_json::json!(["B.sol:L"]),
            "`A.sol:P` should miss the library `B.sol:L` with arguments {arguments:?}"
        );
    }
}

/// A factory dependency outside the output selection must not replace a contract of the same path.
#[test]
fn factory_dependency_path_collision() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_FACTORY_DEPENDENCY_PATH_COLLISION_PATH,
    );
    assert_command_success(&result, "the factory dependency path collision fixture");

    let output = to_solc_standard_json_output(&result.stdout);
    assert_standard_json_errors_contain(
        &output,
        "`B.sol:K_4`, which is the path of another contract",
    );
}

/// The last of two remappings for the same prefix wins, as in solc.
#[test]
fn remappings_last_one_wins() {
    let result =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_REMAPPINGS_ORDER_PATH);
    assert_command_success(&result, "the remappings order input fixture");
    assert_no_errors(&to_solc_standard_json_output(&result.stdout));

    let output: serde_json::Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(
        output["contracts"]["main.sol"]["Main"]["abi"][0]["name"],
        "second"
    );
}

#[test]
fn revert_strings_input_setting() {
    let default =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_REVERT_STRINGS_DEFAULT_PATH);
    assert_command_success(&default, "the default revert strings standard JSON input");
    let default_output = to_solc_standard_json_output(&default.stdout);
    assert_no_errors(&default_output);
    assert!(
        ir_optimized(&default_output, "C.sol", "C").contains(REVERT_STRING_LITERAL),
        "the default settings.debug.revertStrings should keep the revert string"
    );

    let strip =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_REVERT_STRINGS_STRIP_PATH);
    assert_command_success(&strip, "the strip revert strings standard JSON input");
    let strip_output = to_solc_standard_json_output(&strip.stdout);
    assert_no_errors(&strip_output);
    assert!(
        !ir_optimized(&strip_output, "C.sol", "C").contains(REVERT_STRING_LITERAL),
        "the strip settings.debug.revertStrings should remove the revert string"
    );

    assert!(
        bytecode_object(&strip_output, "C.sol", "C").len()
            < bytecode_object(&default_output, "C.sol", "C").len(),
        "the strip settings.debug.revertStrings should yield smaller bytecode than the default"
    );
}

#[test]
fn debug_info_input_setting() {
    let default =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_DEBUG_INFO_DEFAULT_PATH);
    assert_command_success(&default, "the default debug info standard JSON input");
    let default_output = to_solc_standard_json_output(&default.stdout);
    assert_no_errors(&default_output);
    assert!(
        ir_optimized(&default_output, "C.sol", "C").contains(SOURCE_LOCATION_ANNOTATION),
        "the Yul IR should carry source locations by default"
    );

    let empty =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_DEBUG_INFO_EMPTY_PATH);
    assert_command_success(&empty, "the empty debug info standard JSON input");
    let empty_output = to_solc_standard_json_output(&empty.stdout);
    assert_no_errors(&empty_output);
    assert!(
        !ir_optimized(&empty_output, "C.sol", "C").contains(SOURCE_LOCATION_ANNOTATION),
        "an empty settings.debug.debugInfo should remove the source locations"
    );
}

#[test]
fn invalid_debug_input_settings() {
    for (path, error_message) in [
        (
            STANDARD_JSON_REVERT_STRINGS_VERBOSE_DEBUG_PATH,
            "unknown variant `verboseDebug`, expected one of `default`, `strip`, `debug`",
        ),
        (
            STANDARD_JSON_YUL_REVERT_STRINGS_STRIP_PATH,
            r#"Field "settings.debug.revertStrings" cannot be used for Yul."#,
        ),
    ] {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], path);
        let output = to_solc_standard_json_output(&result.stdout);
        assert_standard_json_errors_contain(&output, error_message);
    }
}

/// `settings.metadata.bytecodeHash` set to `none` omits the metadata hash,
/// which is embedded by default.
#[test]
fn metadata_hash_input_setting() {
    let default =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_NEWYORK_DISABLED_PATH);
    assert_command_success(&default, "the default standard JSON input should build");
    let none =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_METADATA_HASH_NONE_PATH);
    assert_command_success(
        &none,
        "the `none` bytecode hash standard JSON input should build",
    );

    let default_output = to_solc_standard_json_output(&default.stdout);
    let none_output = to_solc_standard_json_output(&none.stdout);
    assert_no_errors(&default_output);
    assert_no_errors(&none_output);

    assert!(
        !blob_metadata_hash(&bytecode_object(&default_output, "C.sol", "C")).is_empty(),
        "the blob should embed a metadata hash by default"
    );
    assert!(
        blob_metadata_hash(&bytecode_object(&none_output, "C.sol", "C")).is_empty(),
        "settings.metadata.bytecodeHash `none` should omit the metadata hash"
    );
}

/// `settings.metadata.bytecodeHash` set to `keccak256` is not forwarded to solc,
/// which rejects it, and embeds the metadata hash.
#[test]
fn metadata_hash_keccak256_input_setting() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        crate::cli_utils::STANDARD_JSON_METADATA_HASH_KECCAK256_PATH,
    );
    assert_command_success(
        &result,
        "the `keccak256` bytecode hash standard JSON input should build",
    );

    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);
    assert!(
        !blob_metadata_hash(&bytecode_object(&output, "C.sol", "C")).is_empty(),
        "settings.metadata.bytecodeHash `keccak256` should embed the metadata hash"
    );
}

/// A source whose content does not match its keccak256 hash is rejected.
#[test]
fn source_keccak256_mismatch() {
    let mismatch = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_SOURCE_KECCAK256_MISMATCH_PATH,
    );
    let mismatch_output = to_solc_standard_json_output(&mismatch.stdout);
    assert_standard_json_errors_contain(&mismatch_output, SOURCE_HASH_MISMATCH_ERROR);

    let matching =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_SOURCE_KECCAK256_MATCH_PATH);
    assert_command_success(&matching, "a source matching its keccak256 hash");
    let matching_output = to_solc_standard_json_output(&matching.stdout);
    assert_no_errors(&matching_output);
    assert!(bytecode_object(
        &matching_output,
        TRANSIENT_COUNTER_SOURCE_PATH,
        TRANSIENT_COUNTER_CONTRACT_NAME
    )
    .starts_with(PVM_BLOB_START));
}

/// Settings with an omitted or empty optimizer compile.
#[test]
fn optimizer_input_setting_omitted() {
    for path in [
        STANDARD_JSON_NO_OPTIMIZER_PATH,
        STANDARD_JSON_EMPTY_OPTIMIZER_PATH,
    ] {
        let result = execute_resolc_with_stdin_input(&[JSON_OPTION], path);
        assert_command_success(&result, path);
        let output = to_solc_standard_json_output(&result.stdout);
        assert_no_errors(&output);
        assert!(bytecode_object(
            &output,
            TRANSIENT_COUNTER_SOURCE_PATH,
            TRANSIENT_COUNTER_CONTRACT_NAME
        )
        .starts_with(PVM_BLOB_START));
    }
}

/// Extracts the `settings.optimizer.runs` solc recorded in the metadata of `path`/`name`.
fn solc_metadata_optimizer_runs(output: &SolcStandardJsonOutput, path: &str, name: &str) -> u64 {
    let solc_metadata = output
        .contracts
        .get(path)
        .and_then(|file| file.get(name))
        .and_then(|contract| contract.metadata.get("solc_metadata"))
        .and_then(|solc_metadata| solc_metadata.as_str())
        .unwrap_or_else(|| panic!("the solc metadata of `{name}` in `{path}` should exist"));
    serde_json::from_str::<serde_json::Value>(solc_metadata).unwrap()["settings"]["optimizer"]
        ["runs"]
        .as_u64()
        .expect("the solc metadata should record the optimizer runs")
}

/// `settings.optimizer.runs` reaches solc, which optimizes the Yul IR for it.
#[test]
fn optimizer_runs_input_setting() {
    let low =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_OPTIMIZER_RUNS_LOW_PATH);
    assert_command_success(&low, "the low optimizer runs standard JSON input");
    let low_output = to_solc_standard_json_output(&low.stdout);
    assert_no_errors(&low_output);

    let high =
        execute_resolc_with_stdin_input(&[JSON_OPTION], STANDARD_JSON_OPTIMIZER_RUNS_HIGH_PATH);
    assert_command_success(&high, "the high optimizer runs standard JSON input");
    let high_output = to_solc_standard_json_output(&high.stdout);
    assert_no_errors(&high_output);

    for (output, runs) in [
        (&low_output, OPTIMIZER_RUNS_LOW),
        (&high_output, OPTIMIZER_RUNS_HIGH),
    ] {
        assert_eq!(
            solc_metadata_optimizer_runs(
                output,
                OPTIMIZER_RUNS_SOURCE_PATH,
                OPTIMIZER_RUNS_CONTRACT_NAME
            ),
            runs,
            "the solc metadata should record settings.optimizer.runs"
        );
    }
    assert_ne!(
        ir_optimized(
            &low_output,
            OPTIMIZER_RUNS_SOURCE_PATH,
            OPTIMIZER_RUNS_CONTRACT_NAME
        ),
        ir_optimized(
            &high_output,
            OPTIMIZER_RUNS_SOURCE_PATH,
            OPTIMIZER_RUNS_CONTRACT_NAME
        ),
        "settings.optimizer.runs should change the optimized Yul IR"
    );
}

/// An experimental EVM version compiles with `settings.experimental` enabled.
#[test]
fn experimental_input_setting() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_EXPERIMENTAL_EVM_VERSION_PATH,
    );
    assert_command_success(&result, "an experimental EVM version");
    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);
    assert!(bytecode_object(
        &output,
        TRANSIENT_COUNTER_SOURCE_PATH,
        TRANSIENT_COUNTER_CONTRACT_NAME
    )
    .starts_with(PVM_BLOB_START));
}

/// The transient storage layout output is passed through from solc.
#[test]
fn transient_storage_layout_requested() {
    let result = execute_resolc_with_stdin_input(
        &[JSON_OPTION],
        STANDARD_JSON_TRANSIENT_STORAGE_LAYOUT_PATH,
    );
    assert_command_success(&result, "requesting the transient storage layout");
    let output = to_solc_standard_json_output(&result.stdout);
    assert_no_errors(&output);

    let contract = output
        .contracts
        .get(TRANSIENT_COUNTER_SOURCE_PATH)
        .and_then(|file| file.get(TRANSIENT_COUNTER_CONTRACT_NAME))
        .expect("the transient counter contract should exist");
    let storage_label = contract
        .transient_storage_layout
        .get("storage")
        .and_then(|storage| storage.get(0))
        .and_then(|slot| slot.get("label"))
        .and_then(|label| label.as_str());
    assert_eq!(storage_label, Some("counter"));
}
