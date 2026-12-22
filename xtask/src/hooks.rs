//! Installs the local git hooks that enforce the same gates as CI.
//!
//! A rule that only lives in a document is followed until the first rushed
//! commit. The pre-commit hook runs `cargo xtask check`; the message hook
//! requires the DCO trailer. Both are installed by `cargo xtask install-hooks`
//! and are deliberately not committed: hooks are per-clone, and a hook file in
//! the tree would be silently ignored anyway.

/// Writes `.git/hooks/pre-commit` and `.git/hooks/commit-msg`.
pub(crate) fn install_hooks() -> Result<(), String> {
    let root = super::workspace_root();
    let hooks = root.join(".git/hooks");
    if !hooks.is_dir() {
        return Err(format!(
            "install-hooks: {} is not a git directory",
            hooks.display()
        ));
    }

    write_hook(
        &hooks.join("pre-commit"),
        "#!/bin/sh\n\
         # Installed by `cargo xtask install-hooks`.\n\
         set -e\n\
         cargo xtask check\n",
    )?;
    write_hook(
        &hooks.join("commit-msg"),
        "#!/bin/sh\n\
         # Installed by `cargo xtask install-hooks`.\n\
         if ! grep -q '^Signed-off-by: ' \"$1\"; then\n\
         \x20 echo 'commit-msg: add a DCO trailer with `git commit -s`' >&2\n\
         \x20 exit 1\n\
         fi\n",
    )?;

    println!(
        "install-hooks: pre-commit runs `cargo xtask check`, commit-msg requires Signed-off-by"
    );
    Ok(())
}

fn write_hook(path: &std::path::Path, body: &str) -> Result<(), String> {
    std::fs::write(path, body)
        .map_err(|error| format!("install-hooks: cannot write {}: {error}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)
            .map_err(|error| format!("install-hooks: cannot stat {}: {error}", path.display()))?
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions)
            .map_err(|error| format!("install-hooks: cannot chmod {}: {error}", path.display()))?;
    }
    Ok(())
}
