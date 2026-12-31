//! Day, Evening and Night: a brightness for each monitor. What's saved is in a
//! small text file, so that other apps on this PC show the same presets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Each preset and the brightness, in percent, of a monitor it has none saved for.
pub const PRESETS: [(&str, u32); 3] = [("Day", 90), ("Evening", 60), ("Night", 20)];

/// By preset, then by model id: the brightness in percent.
pub type Saved = BTreeMap<String, BTreeMap<String, u32>>;

/// %APPDATA%\com.wajenaqv.dimple\presets.txt
fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("com.wajenaqv.dimple").join("presets.txt"))
}

/// What has been saved; nothing yet is an empty map.
pub fn saved() -> Saved {
    file().map(|f| read(&f)).unwrap_or_default()
}

/// The brightness, in percent, a preset has for a model.
pub fn level(saved: &Saved, preset: &str, usual: u32, id: &str) -> u32 {
    saved.get(preset).and_then(|p| p.get(id)).copied().unwrap_or(usual)
}

/// Keep these brightnesses for a preset. Monitors that aren't there now keep theirs.
pub fn save(preset: &str, levels: &BTreeMap<String, u32>) -> Result<Saved, String> {
    write(&file().ok_or("Windows didn't say where to keep the presets.")?, preset, levels)
}

/// One line each: "Day SAM75CB 90". Lines that make no sense are left out.
fn read(file: &Path) -> Saved {
    let mut saved = Saved::new();
    for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [preset, id, level] = words[..] else { continue };
        let Ok(level) = level.parse::<u32>() else { continue };
        if level <= 100 && PRESETS.iter().any(|(p, _)| *p == preset) {
            saved.entry(preset.to_string()).or_default().insert(id.to_string(), level);
        }
    }
    saved
}

fn write(file: &Path, preset: &str, levels: &BTreeMap<String, u32>) -> Result<Saved, String> {
    if !PRESETS.iter().any(|(p, _)| *p == preset) {
        return Err(format!("There is no preset called {preset}."));
    }
    let mut saved = read(file);
    let mine = saved.entry(preset.to_string()).or_default();
    // (an id is one word; a monitor without one can't be told apart, so it isn't kept)
    mine.extend(levels.iter().filter(|(id, _)| !id.is_empty() && !id.contains(char::is_whitespace)).map(|(id, l)| (id.clone(), (*l).min(100))));
    let text: String = saved.iter().flat_map(|(p, all)| all.iter().map(move |(id, l)| format!("{p} {id} {l}\n"))).collect();
    // a new file, then swapped in: a crash can't leave half a file
    let new = file.with_extension("new");
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))
        .and_then(|_| std::fs::write(&new, text))
        .and_then(|_| std::fs::rename(&new, file))
        .map_err(|e| format!("Couldn't save the preset: {e}"))?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_it_is_told_and_what_it_had() {
        let file = std::env::temp_dir().join(format!("dimple-presets-{}", std::process::id())).join("presets.txt");
        assert!(read(&file).is_empty());
        let one = |id: &str, level| BTreeMap::from([(id.to_string(), level)]);
        write(&file, "Day", &one("SAM75CB", 80)).unwrap();
        write(&file, "Day", &one("GSM5C64", 140)).unwrap();
        write(&file, "Night", &one("", 5)).unwrap();
        assert!(write(&file, "Noon", &one("SAM75CB", 5)).is_err());
        let saved = read(&file);
        assert_eq!(level(&saved, "Day", 90, "SAM75CB"), 80);
        assert_eq!(level(&saved, "Day", 90, "GSM5C64"), 100);
        assert_eq!(level(&saved, "Night", 20, "SAM75CB"), 20);
        std::fs::write(&file, "Day SAM75CB lots\nnonsense\nNight SAM75CB 7\n").unwrap();
        assert_eq!(read(&file), Saved::from([("Night".to_string(), one("SAM75CB", 7))]));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
