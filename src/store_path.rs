use anyhow::{Result, bail};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct StorePath {
    pub path: String,
    pub hash: String,
    pub name: String,
    pub nar_size: u64,
    pub references: Vec<String>,
    pub signatures: Vec<String>,
}

impl StorePath {
    pub fn parse(path: &str) -> Result<(String, String)> {
        let Some(base) = path.strip_prefix("/nix/store/") else {
            bail!("Invalid store path: {path}");
        };
        let Some((hash, name)) = base.split_once('-') else {
            bail!("Invalid store path format: {path}");
        };
        if hash.len() != 32 {
            bail!("Invalid store path hash length: {hash}");
        }

        Ok((hash.to_string(), name.to_string()))
    }

    pub fn is_signed(&self) -> bool {
        !self.signatures.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct StorePathGraph {
    pub paths: Vec<StorePath>,
    pub roots: Vec<String>,
    index: HashMap<String, usize>,
}

impl StorePathGraph {
    pub fn add_path(&mut self, path: StorePath) {
        self.index.insert(path.path.clone(), self.paths.len());
        self.paths.push(path);
    }

    pub fn get_path(&self, path: &str) -> Option<&StorePath> {
        self.index.get(path).map(|&i| &self.paths[i])
    }

    pub fn index_of(&self, path: &str) -> Option<usize> {
        self.index.get(path).copied()
    }

    /// References of `path` that are part of the graph, without itself.
    pub fn get_references(&self, path: &str) -> Vec<&StorePath> {
        self.get_path(path)
            .into_iter()
            .flat_map(|p| &p.references)
            .filter(|r| *r != path)
            .filter_map(|r| self.get_path(r))
            .collect()
    }

    /// Reverse adjacency list (path → referrers).
    pub fn build_referrers(&self) -> HashMap<String, Vec<String>> {
        let mut referrers: HashMap<String, Vec<String>> = HashMap::with_capacity(self.paths.len());
        for p in &self.paths {
            for r in &p.references {
                if r != &p.path {
                    referrers.entry(r.clone()).or_default().push(p.path.clone());
                }
            }
        }
        referrers
    }

    /// Prefix names shared by several paths with a slice of their hash.
    pub fn disambiguate_names(&mut self) {
        let mut name_counts: HashMap<String, usize> = HashMap::new();
        for path in &self.paths {
            *name_counts.entry(path.name.clone()).or_default() += 1;
        }

        for path in &mut self.paths {
            if name_counts[&path.name] > 1 {
                path.name = format!("{}-{}", &path.hash[..8], path.name);
            }
        }
    }
}
