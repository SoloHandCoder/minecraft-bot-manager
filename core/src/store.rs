//! Saves bots, scripts and accounts as plain files in one folder.

use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Serialize, de::DeserializeOwned};

use crate::{
    script::Variables,
    types::{BotConfig, Error, Result, ScriptSettings, Settings},
};

const STARTER_SCRIPTS: &[(&str, &str)] = &[
    (
        "Find a block",
        include_str!("../starter-scripts/find-a-block.sk"),
    ),
    (
        "Collect items",
        include_str!("../starter-scripts/collect-items.sk"),
    ),
    (
        "Follow a player",
        include_str!("../starter-scripts/follow-a-player.sk"),
    ),
    (
        "Trade with a villager",
        include_str!("../starter-scripts/trade-with-a-villager.sk"),
    ),
    ("Guard", include_str!("../starter-scripts/guard.sk")),
    (
        "Chat commands",
        include_str!("../starter-scripts/chat-commands.sk"),
    ),
];

#[derive(Clone, Debug)]
pub struct Store {
    dir: PathBuf,
    variables: Arc<Variables>,
}

impl Store {
    /// Opens the folder, creating it with the starter scripts the first time.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        let store = Self {
            variables: Variables::open(dir.join("variables.json")),
            dir,
        };
        let scripts = store.scripts_dir();
        if !scripts.exists() {
            fs::create_dir_all(&scripts).map_err(|e| io(&scripts, e))?;
            for (name, source) in STARTER_SCRIPTS {
                store.save_script(name, source)?;
            }
        }
        Ok(store)
    }

    /// What all scripts of all bots share.
    pub(crate) fn variables(&self) -> &Arc<Variables> {
        &self.variables
    }

    fn scripts_dir(&self) -> PathBuf {
        self.dir.join("scripts")
    }

    pub fn load_bots(&self) -> Result<Vec<BotConfig>> {
        self.load("bots.json")
    }

    pub fn save_bots(&self, bots: &[BotConfig]) -> Result<()> {
        self.save("bots.json", bots, false)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn settings(&self) -> Result<Settings> {
        self.load("settings.json")
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.save("settings.json", settings, false)
    }

    /// Only holds scripts whose settings were changed.
    pub fn script_settings(&self) -> Result<BTreeMap<String, ScriptSettings>> {
        self.load("scripts.json")
    }

    pub fn save_script_settings(&self, name: &str, settings: ScriptSettings) -> Result<()> {
        check_script_name(name)?;
        let mut all = self.script_settings()?;
        all.insert(name.to_owned(), settings);
        self.save("scripts.json", &all, false)
    }

    pub(crate) fn load<T: DeserializeOwned + Default>(&self, file: &str) -> Result<T> {
        let path = self.dir.join(file);
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| Error::Damaged {
                path: path.display().to_string(),
                source,
            }),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
            Err(e) => Err(io(&path, e)),
        }
    }

    pub(crate) fn save<T: Serialize + ?Sized>(
        &self,
        file: &str,
        value: &T,
        private: bool,
    ) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(value).expect("our types always serialise");
        write_atomic(&self.dir.join(file), &bytes, private)
    }

    pub fn list_scripts(&self) -> Result<Vec<String>> {
        let dir = self.scripts_dir();
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| io(&dir, e))? {
            let path = entry.map_err(|e| io(&dir, e))?.path();
            if path.extension().is_some_and(|e| e == "sk")
                && let Some(name) = path.file_stem().and_then(|s| s.to_str())
                && check_script_name(name).is_ok()
            {
                names.push(name.to_owned());
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        Ok(names)
    }

    pub fn read_script(&self, name: &str) -> Result<String> {
        let path = self.script_path(name)?;
        fs::read_to_string(&path).map_err(|e| io(&path, e))
    }

    /// The scripts whose functions this one can use. One that can't be read is
    /// left out.
    pub fn other_scripts(&self, name: &str) -> Vec<(String, String)> {
        let names = self.list_scripts().unwrap_or_default();
        let others = names.into_iter().filter(|other| other != name);
        others
            .filter_map(|other| {
                let source = self.read_script(&other).ok()?;
                Some((other, source))
            })
            .collect()
    }

    /// Finds the first mistake in a script.
    pub fn check_script(&self, name: &str, source: &str) -> Result<()> {
        crate::check_syntax(source, &self.other_scripts(name)).map_err(Error::Invalid)
    }

    pub fn save_script(&self, name: &str, source: &str) -> Result<()> {
        write_atomic(&self.script_path(name)?, source.as_bytes(), false)
    }

    pub fn create_script(&self, name: &str, source: &str) -> Result<()> {
        if self.script_path(name)?.exists() {
            return Err(Error::invalid(format!(
                "There is already a script called \"{name}\"."
            )));
        }
        self.save_script(name, source)
    }

    pub fn delete_script(&self, name: &str) -> Result<()> {
        let path = self.script_path(name)?;
        fs::remove_file(&path).map_err(|e| io(&path, e))?;
        let mut settings = self.script_settings()?;
        if settings.remove(name).is_some() {
            self.save("scripts.json", &settings, false)?;
        }
        Ok(())
    }

    fn script_path(&self, name: &str) -> Result<PathBuf> {
        check_script_name(name)?;
        Ok(self.scripts_dir().join(format!("{name}.sk")))
    }
}

/// Script names become file names, so nothing that could leave the folder.
fn check_script_name(name: &str) -> Result<()> {
    let ok = (1..=64).contains(&name.len())
        && name.trim() == name
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " -_".contains(c));
    if ok {
        Ok(())
    } else {
        Err(Error::invalid(
            "Script names can use letters, numbers, spaces, - and _, up to 64 characters.",
        ))
    }
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.display().to_string(),
        source,
    }
}

/// Writes to a temporary file first so a crash can't leave half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(&tmp).map_err(|e| io(&tmp, e))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| io(&tmp, e))?;
    drop(file);
    fs::rename(&tmp, path).map_err(|e| io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Login;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        (dir, store)
    }

    #[test]
    fn starter_scripts_appear_once_and_stay_deleted() {
        let (dir, store) = store();
        assert_eq!(store.list_scripts().unwrap().len(), STARTER_SCRIPTS.len());
        store.delete_script("Find a block").unwrap();
        let reopened = Store::open(dir.path()).unwrap();
        assert_eq!(
            reopened.list_scripts().unwrap().len(),
            STARTER_SCRIPTS.len() - 1
        );
    }

    #[test]
    fn starter_scripts_have_no_mistakes() {
        for (name, source) in STARTER_SCRIPTS {
            crate::check_syntax(source, &[]).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn script_names_cannot_escape_the_folder() {
        let (_dir, store) = store();
        for name in ["../evil", "a/b", "a\\b", "", " x", "x.sk", "C:x"] {
            assert!(store.save_script(name, "").is_err(), "{name:?}");
        }
    }

    #[test]
    fn creating_never_overwrites() {
        let (_dir, store) = store();
        store.create_script("Mine", "return 1").unwrap();
        assert!(store.create_script("Mine", "return 2").is_err());
        assert_eq!(store.read_script("Mine").unwrap(), "return 1");
    }

    #[test]
    fn bots_round_trip_and_damage_is_reported() {
        let (dir, store) = store();
        assert!(store.load_bots().unwrap().is_empty());
        let bots = vec![BotConfig {
            id: "1".into(),
            name: "Miner".into(),
            server: "localhost".into(),
            login: Login::Offline {
                username: "Miner".into(),
            },
            auto_reconnect: true,
            minecraft_version: None,
        }];
        store.save_bots(&bots).unwrap();
        assert_eq!(store.load_bots().unwrap(), bots);
        fs::write(dir.path().join("bots.json"), "{oops").unwrap();
        assert!(matches!(store.load_bots(), Err(Error::Damaged { .. })));
    }
}
