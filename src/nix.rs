use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::process::Stdio;
use tokio::process::Command;

use crate::store_path::{StorePath, StorePathGraph};

#[derive(Debug, Deserialize)]
struct NixPathInfo {
    #[serde(rename = "narSize")]
    nar_size: u64,
    references: Vec<String>,
    signatures: Option<Vec<String>>,
}

#[derive(Debug, Default, Clone)]
pub struct QueryOptions {
    pub store: Option<String>,
    pub nix_options: Vec<(String, String)>,
    pub file: Option<String>,
    pub derivation: bool,
    pub impure: bool,
}

/// `--file`/`--derivation` are subcommand flags, so this builds up to and
/// including `path-info` before applying them.
fn path_info_cmd(opts: &QueryOptions) -> Command {
    let mut cmd = Command::new("nix");
    cmd.arg("--extra-experimental-features")
        .arg("nix-command flakes")
        .arg("path-info")
        .arg("--json");

    for (name, value) in &opts.nix_options {
        cmd.arg("--option").arg(name).arg(value);
    }
    if let Some(store_url) = &opts.store {
        cmd.arg("--store").arg(store_url);
    }
    if let Some(file_path) = &opts.file {
        cmd.arg("--file").arg(file_path);
    }
    if opts.derivation {
        cmd.arg("--derivation");
    }
    if opts.impure {
        cmd.arg("--impure");
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd
}

async fn run_path_info<T: serde::de::DeserializeOwned>(mut cmd: Command) -> Result<T> {
    let output = cmd.output().await.context("Failed to run nix path-info")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("nix path-info failed: {stderr}");
    }
    serde_json::from_slice(&output.stdout).context("Failed to parse nix path-info JSON")
}

async fn resolve_paths(paths: &[String], opts: &QueryOptions) -> Result<Vec<String>> {
    let mut cmd = path_info_cmd(opts);
    cmd.args(paths);

    // For paths not in the store nix emits `"<path>": null` with exit 0, so
    // the value side must tolerate null instead of forcing NixPathInfo.
    let map: HashMap<String, Option<serde_json::Value>> = run_path_info(cmd).await?;

    let mut resolved = Vec::with_capacity(map.len());
    for (path, info) in map {
        if info.is_none() {
            anyhow::bail!(
                "'{path}' is not in the store (garbage-collected, or pass --derivation for unbuilt outputs)"
            );
        }
        resolved.push(path);
    }
    Ok(resolved)
}

/// Load the closure of `paths`, which may be store paths or installables.
pub async fn query_path_info(paths: &[String], opts: &QueryOptions) -> Result<StorePathGraph> {
    let resolved_paths = resolve_paths(paths, opts).await?;

    // resolved_paths are store paths; --file would misinterpret them as attrs.
    let mut cmd = path_info_cmd(&QueryOptions {
        file: None,
        ..opts.clone()
    });
    cmd.arg("--recursive").args(&resolved_paths);

    let path_info_map: HashMap<String, NixPathInfo> = run_path_info(cmd).await?;

    let mut graph = StorePathGraph::default();
    for (path, info) in path_info_map {
        let (hash, name) = StorePath::parse(&path)?;
        graph.add_path(StorePath {
            path,
            hash,
            name,
            nar_size: info.nar_size,
            references: info.references,
            signatures: info.signatures.unwrap_or_default(),
        });
    }

    graph.roots = resolved_paths;
    graph.disambiguate_names();

    Ok(graph)
}

/// Where the user's profile may live, most specific first. `~/.nix-profile`
/// points at whichever of the other locations is in use, but is absent when
/// `use-xdg-base-directories` is enabled.
fn user_profile_candidates(
    home: Option<&str>,
    xdg_state_home: Option<&str>,
    user: Option<&str>,
) -> Vec<String> {
    let state_home = xdg_state_home
        .map(str::to_string)
        .or_else(|| home.map(|h| format!("{h}/.local/state")));
    [
        home.map(|h| format!("{h}/.nix-profile")),
        state_home.map(|s| format!("{s}/nix/profiles/profile")),
        user.map(|u| format!("/nix/var/nix/profiles/per-user/{u}/profile")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub async fn get_default_roots() -> Result<Vec<String>> {
    let mut roots = Vec::new();

    let system_profile = "/nix/var/nix/profiles/system";
    if tokio::fs::metadata(system_profile).await.is_ok() {
        roots.push(system_profile.to_string());
    }

    let env = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    let (home, state_home, user) = (env("HOME"), env("XDG_STATE_HOME"), env("USER"));
    for profile in user_profile_candidates(home.as_deref(), state_home.as_deref(), user.as_deref())
    {
        if tokio::fs::metadata(&profile).await.is_ok() {
            roots.push(profile);
            break;
        }
    }

    if roots.is_empty() {
        anyhow::bail!("no system or user profile found; pass a store path or installable");
    }

    Ok(roots)
}

#[cfg(test)]
mod tests {
    use super::user_profile_candidates;

    #[test]
    fn user_profile_locations() {
        assert_eq!(
            user_profile_candidates(Some("/home/u"), None, Some("u")),
            [
                "/home/u/.nix-profile",
                "/home/u/.local/state/nix/profiles/profile",
                "/nix/var/nix/profiles/per-user/u/profile",
            ]
        );
        assert_eq!(
            user_profile_candidates(Some("/home/u"), Some("/state"), None),
            ["/home/u/.nix-profile", "/state/nix/profiles/profile"]
        );
        assert!(user_profile_candidates(None, None, None).is_empty());
    }
}
