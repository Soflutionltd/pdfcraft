//! Desktop platform integrations that do not open the editor.
#[cfg(target_os = "macos")]
#[test]
fn finder_print_uses_the_selected_files_and_respects_cancellation() {
    use std::os::unix::fs::DirBuilderExt;
    use std::process::Command;

    let root = std::env::temp_dir().join(format!("pdfcraft-finder-test-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let test = root.join("finder-print-test");
    let compile = Command::new("xcrun")
        .args(["--sdk", "macosx", "clang", "-fobjc-arc", "-Wall", "-Wextra", "-Werror"])
        .args(["-framework", "AppKit", "-framework", "PDFKit", "tests/it/finder_print.m", "-o"])
        .arg(&test)
        .status()
        .unwrap();
    assert!(compile.success());
    let status = Command::new(&test).arg(&root).status().unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(status.success());
}
