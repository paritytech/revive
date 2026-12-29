use revive_common::ObjectFormat;

use crate::tests::cli::metadata::blob_metadata_hash;

use crate::cli_utils::{
    assert_command_failure, assert_command_success, execute_resolc, execute_resolc_in_directory,
    execute_resolc_with_stdin_input, CommandResult, SOLIDITY_DEPENDENCY_CONTRACT_PATH,
    SOLIDITY_INCLUDED_LIBRARY_INCLUDE_PATH, SOLIDITY_INCLUDED_LIBRARY_MAIN_PATH,
    SOLIDITY_LIBRARY_ADDRESS_CONTRACT_PATH, SOLIDITY_LIBRARY_CALL_CONTRACT_PATH,
    SOLIDITY_LINK_INDEPENDENT_OBJECTS_PATH, SOLIDITY_TWO_LIBRARIES_PATH,
};

const INCLUDED_LIBRARY_SOURCE_NAME: &str = "dependency/increment.sol";
const INCLUDED_LIBRARY_ADDRESS: &str = "1111111111111111111111111111111111111111";
const ADD_ONE_LIBRARY_ADDRESS: &str = "1111111111111111111111111111111111111111";
const ADD_TWO_LIBRARY_ADDRESS: &str = "2222222222222222222222222222222222222222";
const LIBRARY_LIST_SEPARATORS: [&str; 2] = [",", " "];
const SOURCE_NAME_WITH_COLON: &str = "x:y.sol";

/// Asserts that the `--bin` output holds the addresses of both libraries.
fn assert_two_libraries_linked(output: &CommandResult, message: &str) {
    assert_command_success(output, message);
    assert!(
        output.stdout.contains(ADD_ONE_LIBRARY_ADDRESS)
            && output.stdout.contains(ADD_TWO_LIBRARY_ADDRESS),
        "{message}: the libraries are not linked: {}",
        output.stderr
    );
}

/// Test deploy time linking a contract with unresolved factory dependencies.
#[test]
fn deploy_time_linking_works() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    std::fs::copy(
        SOLIDITY_DEPENDENCY_CONTRACT_PATH,
        temp_dir.path().join("dependency.sol"),
    )
    .unwrap();

    assert_command_success(
        &execute_resolc_in_directory(&["dependency.sol", "--bin", "-o", "."], temp_dir.path()),
        "Missing libraries should compile fine",
    );

    let dependency_blob_path = "dependency.sol:Dependency.pvm";
    let blob_path = "dependency.sol:TestAssert.pvm";

    let output = execute_resolc_in_directory(
        &["--link", blob_path, dependency_blob_path],
        temp_dir.path(),
    );
    assert_command_success(&output, "The linker mode with missing library should work");
    assert!(output.stdout.contains("still unresolved"));

    let output = execute_resolc_in_directory(
        &[
            "--link",
            "--libraries",
            "dependency.sol:Assert=0x0000000000000000000000000000000000000001",
            "--libraries",
            "dependency.sol:AssertNe=0x0000000000000000000000000000000000000002",
            blob_path,
            dependency_blob_path,
        ],
        temp_dir.path(),
    );
    assert_command_success(&output, "The linker mode with all library should work");
    assert!(!output.stdout.contains("still unresolved"));
    assert!(
        !blob_metadata_hash(&hex::encode(
            std::fs::read(temp_dir.path().join(blob_path)).unwrap(),
        ))
        .is_empty(),
        "Deploy time linking should keep the metadata hash"
    );
}

/// Test deploy time linking from the output directory, with the factory dependency in a
/// subdirectory, as the output files follow the directories of their sources.
#[test]
fn deploy_time_linking_works_from_nested_output_directory() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let source_directory = temp_dir.path().join("sub");
    let output_directory = temp_dir.path().join("out");
    std::fs::create_dir(&source_directory).unwrap();
    std::fs::copy(
        SOLIDITY_DEPENDENCY_CONTRACT_PATH,
        source_directory.join("dependency.sol"),
    )
    .unwrap();

    assert_command_success(
        &execute_resolc_in_directory(
            &["sub/dependency.sol", "--bin", "-o", "out"],
            temp_dir.path(),
        ),
        "Missing libraries should compile fine",
    );

    let blob_path = "sub/dependency.sol:TestAssert.pvm";
    let output = execute_resolc_in_directory(
        &[
            "--link",
            "--libraries",
            "sub/dependency.sol:Assert=0x0000000000000000000000000000000000000001",
            "--libraries",
            "sub/dependency.sol:AssertNe=0x0000000000000000000000000000000000000002",
            blob_path,
            "sub/dependency.sol:Dependency.pvm",
        ],
        &output_directory,
    );
    assert_command_success(&output, "The linker mode with all libraries");
    assert!(!output.stdout.contains("still unresolved"));
    assert_eq!(
        ObjectFormat::try_from(
            std::fs::read(output_directory.join(blob_path))
                .unwrap()
                .as_slice()
        )
        .unwrap(),
        ObjectFormat::PVM
    );
}

#[test]
fn emits_unlinked_binary_warning() {
    let output = execute_resolc(&[SOLIDITY_DEPENDENCY_CONTRACT_PATH, "--bin"]);
    assert_command_success(&output, "Missing libraries should compile fine");
    assert!(output.stderr.contains("is unlinked"));
}

/// Compiles the contract importing its library through an include path with `--libraries`.
fn execute_resolc_with_included_library(library_source: &str) -> CommandResult {
    execute_resolc(&[
        SOLIDITY_INCLUDED_LIBRARY_MAIN_PATH,
        "--bin",
        "--base-path",
        ".",
        "--include-path",
        SOLIDITY_INCLUDED_LIBRARY_INCLUDE_PATH,
        "--libraries",
        &format!("{library_source}:Increment=0x{INCLUDED_LIBRARY_ADDRESS}"),
    ])
}

/// A library found through an include path links by its source unit name.
#[test]
fn links_library_found_through_include_path() {
    let output = execute_resolc_with_included_library(INCLUDED_LIBRARY_SOURCE_NAME);
    assert_command_success(&output, "Linking a library found through an include path");
    assert!(
        output.stdout.contains(INCLUDED_LIBRARY_ADDRESS),
        "the library is not linked: {}",
        output.stderr
    );
    assert!(
        !output.stderr.contains("is unlinked"),
        "unexpected unlinked warning: {}",
        output.stderr
    );
}

/// The file system path of a library is not its source unit name and adds no source.
#[test]
fn library_file_system_path_adds_no_source() {
    let library_path =
        format!("{SOLIDITY_INCLUDED_LIBRARY_INCLUDE_PATH}/{INCLUDED_LIBRARY_SOURCE_NAME}");
    let output = execute_resolc_with_included_library(&library_path);
    assert_command_success(&output, "A library key that names no source unit");
    assert!(output.stderr.contains("is unlinked"));
    assert!(
        !output.stdout.contains(&library_path),
        "the library file is compiled as an input: {}",
        output.stdout
    );
}

/// Test that a library argument with more than one `=` is rejected.
#[test]
fn libraries_multiple_equal_signs_fails() {
    let library = format!(
        "{SOLIDITY_LIBRARY_CALL_CONTRACT_PATH}:L=0x1111111111111111111111111111111111111111=0x2222222222222222222222222222222222222222"
    );
    let output = execute_resolc(&[
        "--bin",
        "--libraries",
        &library,
        SOLIDITY_LIBRARY_CALL_CONTRACT_PATH,
    ]);
    assert_command_failure(&output, "Multiple equal signs in a library argument");
    assert!(output
        .stderr
        .contains("Only one equal sign `=` is allowed in the library string"));
}

/// One `--libraries` argument takes a comma or whitespace separated list.
#[test]
fn libraries_list_in_one_argument_links() {
    for separator in LIBRARY_LIST_SEPARATORS {
        let libraries = format!(
            "{SOLIDITY_TWO_LIBRARIES_PATH}:AddOne=0x{ADD_ONE_LIBRARY_ADDRESS}{separator}{SOLIDITY_TWO_LIBRARIES_PATH}:AddTwo=0x{ADD_TWO_LIBRARY_ADDRESS}"
        );
        let output = execute_resolc(&[
            SOLIDITY_TWO_LIBRARIES_PATH,
            "--bin",
            "--libraries",
            &libraries,
        ]);
        assert_two_libraries_linked(&output, &format!("A list separated by {separator:?}"));
    }
}

/// A library links when the path of its source file contains `:`.
#[test]
fn libraries_source_path_with_colon_links() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    std::fs::copy(
        SOLIDITY_TWO_LIBRARIES_PATH,
        temp_dir.path().join(SOURCE_NAME_WITH_COLON),
    )
    .unwrap();

    let output = execute_resolc_in_directory(
        &[
            SOURCE_NAME_WITH_COLON,
            "--bin",
            "--libraries",
            &format!("{SOURCE_NAME_WITH_COLON}:AddOne=0x{ADD_ONE_LIBRARY_ADDRESS}"),
            "--libraries",
            &format!("{SOURCE_NAME_WITH_COLON}:AddTwo=0x{ADD_TWO_LIBRARY_ADDRESS}"),
        ],
        temp_dir.path(),
    );
    assert_two_libraries_linked(&output, "A source path with a colon");
}

/// Test that linking an object does not depend on the other objects being linked.
///
/// The metadata hash is disabled because the metadata records the libraries
/// passed at compile time, which differ between the two builds compared here.
#[test]
fn link_output_is_independent_of_other_inputs() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let unlinked_directory = temp_dir.path().join("out");
    let reference_directory = temp_dir.path().join("ref");
    let source_path = temp_dir.path().join("x.sol");
    std::fs::copy(SOLIDITY_LINK_INDEPENDENT_OBJECTS_PATH, &source_path).unwrap();
    let library = "x.sol:L=0x1111111111111111111111111111111111111111";

    assert_command_success(
        &execute_resolc_in_directory(
            &[
                "x.sol",
                "--bin",
                "--metadata-hash",
                "none",
                "-o",
                unlinked_directory.to_str().unwrap(),
            ],
            temp_dir.path(),
        ),
        "Missing libraries should compile fine",
    );
    assert_command_success(
        &execute_resolc_in_directory(
            &[
                "x.sol",
                "--bin",
                "--metadata-hash",
                "none",
                "-o",
                reference_directory.to_str().unwrap(),
                "--libraries",
                library,
            ],
            temp_dir.path(),
        ),
        "Compiling with libraries should work",
    );

    let blob_a_path = unlinked_directory.join("x.sol:A.pvm");
    let blob_b_path = unlinked_directory.join("x.sol:B.pvm");
    let unlinked_b = std::fs::read(&blob_b_path).unwrap();

    let output = execute_resolc(&[
        "--link",
        "--libraries",
        library,
        blob_b_path.to_str().unwrap(),
    ]);
    assert_command_success(&output, "Linking B alone should work");
    let linked_b_alone = std::fs::read(&blob_b_path).unwrap();

    std::fs::write(&blob_b_path, unlinked_b).unwrap();
    let output = execute_resolc(&[
        "--link",
        "--libraries",
        library,
        blob_a_path.to_str().unwrap(),
        blob_b_path.to_str().unwrap(),
    ]);
    assert_command_success(&output, "Linking A and B together should work");
    let linked_b_with_a = std::fs::read(&blob_b_path).unwrap();

    let reference_b = std::fs::read(reference_directory.join("x.sol:B.pvm")).unwrap();
    assert!(
        linked_b_alone == linked_b_with_a,
        "Linking B together with A should not change B"
    );
    assert!(
        linked_b_alone == reference_b,
        "Linking B should match compile time linking"
    );
}

/// Test that a linked library blob does not resolve its own library address symbol.
#[test]
fn library_address_is_not_resolved_from_library_blob() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let source_path = temp_dir
        .path()
        .to_path_buf()
        .join("use_library_address.sol");
    std::fs::copy(SOLIDITY_LIBRARY_ADDRESS_CONTRACT_PATH, &source_path).unwrap();

    assert_command_success(
        &execute_resolc_in_directory(
            &["use_library_address.sol", "--bin", "-o", "."],
            temp_dir.path(),
        ),
        "Missing libraries should compile fine",
    );

    let library_blob_path = format!("{}:L.pvm", source_path.to_str().unwrap());
    let blob_path = format!("{}:K.pvm", source_path.to_str().unwrap());

    let output = execute_resolc(&["--link", &blob_path, &library_blob_path]);
    assert_command_success(&output, "The linker mode with missing library should work");
    assert!(output.stdout.contains("still unresolved"));
    assert_eq!(
        ObjectFormat::try_from(std::fs::read(&blob_path).unwrap().as_slice()).unwrap(),
        ObjectFormat::ELF
    );

    let library_path = "use_library_address.sol:L=0x1111111111111111111111111111111111111111";
    let output = execute_resolc(&["--link", "--libraries", library_path, &blob_path]);
    assert_command_success(&output, "The linker mode with the library should work");
    assert!(!output.stdout.contains("still unresolved"));
    assert_eq!(
        ObjectFormat::try_from(std::fs::read(&blob_path).unwrap().as_slice()).unwrap(),
        ObjectFormat::PVM
    );
}

/// A library defined in the standard input source can be linked.
#[test]
fn links_library_in_stdin_source() {
    let output =
        execute_resolc_with_stdin_input(&["--bin", "-"], SOLIDITY_LIBRARY_CALL_CONTRACT_PATH);
    assert_command_success(
        &output,
        "Compiling a library calling contract without --libraries",
    );
    assert!(output.stderr.contains("<stdin>:U is unlinked"));

    let output = execute_resolc_with_stdin_input(
        &[
            "--bin",
            "--libraries",
            "<stdin>:L=0x1111111111111111111111111111111111111111",
            "-",
        ],
        SOLIDITY_LIBRARY_CALL_CONTRACT_PATH,
    );
    assert_command_success(&output, "Compiling with the library of the standard input");
    assert!(
        !output.stderr.contains("is unlinked"),
        "unexpected unlinked warning: {}",
        output.stderr
    );
}
