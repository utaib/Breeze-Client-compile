//! Checks for a pack the player brings (picked with Android's file picker, or
//! opened with Breeze from a browser or file manager) before it is handed to
//! Minecraft. The file is only read here: never extracted, never written into
//! the game's folders. Minecraft imports it itself.
//!
//! Accepted: `.mcpack` (one pack), `.mcaddon` (several packs), `.mcworld`
//! (a world) and `.mctemplate` (a world template). Each must be a zip with a
//! pack manifest (or, for a world, a `level.dat`), within the size caps.

use serde::Serialize;
use serde_json::Value;
use std::io::{Read, Seek};

/// The largest file Breeze hands over. Big texture packs and worlds run to
/// a few hundred megabytes; anything larger is refused.
pub const MAX_PACK_BYTES: u64 = 512 * 1024 * 1024;
/// The most the zip may unpack to (the game unpacks it, not Breeze).
pub const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MAX_ENTRIES: usize = 50_000;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
const MAX_LANG_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mcpack,
    Mcaddon,
    Mcworld,
    Mctemplate,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Mcpack => "mcpack",
            Kind::Mcaddon => "mcaddon",
            Kind::Mcworld => "mcworld",
            Kind::Mctemplate => "mctemplate",
        }
    }
    pub fn from_name(name: &str) -> Option<Kind> {
        let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
        match ext.as_str() {
            "mcpack" => Some(Kind::Mcpack),
            "mcaddon" => Some(Kind::Mcaddon),
            "mcworld" => Some(Kind::Mcworld),
            "mctemplate" => Some(Kind::Mctemplate),
            _ => None,
        }
    }
}

/// One pack found inside the file.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackEntry {
    pub name: String,
    pub version: String,
    /// What the pack is: Resource pack, Behaviour pack, Skin pack, World template.
    pub kind: String,
    pub uuid: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    pub kind: Kind,
    /// The name the file is handed to the game under.
    pub file_name: String,
    pub size: u64,
    pub packs: Vec<PackEntry>,
    pub world_name: Option<String>,
    /// .mcpack or .mcworld files inside an .mcaddon.
    pub nested: Vec<String>,
}

impl PackInfo {
    /// One line for the log and the screen: the first pack's name and version.
    pub fn title(&self) -> String {
        if let Some(p) = self.packs.first() {
            return format!("{} {}", p.name, p.version);
        }
        self.world_name.clone().unwrap_or_else(|| self.file_name.clone())
    }
}

/// Why a file was refused: a short code for the log and a sentence for the player.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
}

fn refuse(code: &'static str, message: &str) -> Refusal {
    Refusal { code, message: message.to_string() }
}

/// A safe file name for the hand-off: letters, digits, spaces and `._()-`,
/// at most 80 characters, ending in the kind's own extension.
pub fn safe_file_name(display: &str, kind: Kind) -> String {
    let stem = match display.rsplit_once('.') {
        Some((s, e)) if Kind::from_name(&format!("x.{e}")).is_some() => s,
        _ => display,
    };
    let mut clean: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || " ._()-".contains(c) { c } else { '_' })
        .collect();
    clean = clean.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    clean.truncate(80);
    if clean.is_empty() {
        clean = "pack".into();
    }
    format!("{clean}.{}", kind.ext())
}

/// Bedrock manifests often carry `//` and `/* */` comments and trailing
/// commas, which the game accepts. Removes them (outside strings) so a strict
/// JSON reader can read the rest.
pub fn relaxed_json(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(text.len());
    let b: Vec<char> = text.chars().collect();
    let (mut i, mut in_str, mut esc) = (0, false, false);
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            i += 1;
        } else if c == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    // Trailing commas before } or ].
    let mut strict = String::with_capacity(out.len());
    let o: Vec<char> = out.chars().collect();
    let (mut in_str, mut esc) = (false, false);
    for (k, &c) in o.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == ',' {
            let next = o[k + 1..].iter().find(|ch| !ch.is_whitespace());
            if matches!(next, Some('}') | Some(']')) {
                continue;
            }
        }
        strict.push(c);
    }
    serde_json::from_str(&strict).ok()
}

fn version_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Array(parts)) => parts.iter().map(|p| p.as_u64().map(|n| n.to_string()).unwrap_or_else(|| "0".into())).collect::<Vec<_>>().join("."),
        Some(Value::String(s)) => s.chars().take(32).collect(),
        _ => "unknown".into(),
    }
}

fn module_kind(manifest: &Value) -> String {
    let types: Vec<&str> = manifest
        .get("modules")
        .and_then(Value::as_array)
        .map(|m| m.iter().filter_map(|x| x.get("type").and_then(Value::as_str)).collect())
        .unwrap_or_default();
    if types.contains(&"world_template") {
        "World template"
    } else if types.contains(&"skin_pack") {
        "Skin pack"
    } else if types.iter().any(|t| *t == "data" || *t == "script" || *t == "javascript") {
        "Behaviour pack"
    } else if types.contains(&"resources") {
        "Resource pack"
    } else {
        "Pack"
    }
    .to_string()
}

fn clean_text(s: &str, max: usize) -> String {
    // Minecraft formatting codes (§x) and control characters are dropped.
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if skip {
            skip = false;
            continue;
        }
        if c == '§' {
            skip = true;
            continue;
        }
        if !c.is_control() {
            out.push(c);
        }
    }
    out.trim().chars().take(max).collect()
}

fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str, cap: u64) -> Option<String> {
    let f = zip.by_name(name).ok()?;
    if f.size() > cap {
        return None;
    }
    let mut buf = Vec::new();
    f.take(cap).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// The pack's name: the manifest's, or, when that is a translation key
/// (`pack.name`), the line for it in `texts/en_US.lang`.
fn pack_name<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, dir: &str, raw: &str) -> String {
    if !raw.contains(' ') && raw.contains('.') && !raw.ends_with('.') {
        if let Some(lang) = read_entry(zip, &format!("{dir}texts/en_US.lang"), MAX_LANG_BYTES) {
            for line in lang.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if k.trim() == raw {
                        let v = v.split('#').next().unwrap_or(v);
                        let n = clean_text(v, 64);
                        if !n.is_empty() {
                            return n;
                        }
                    }
                }
            }
        }
    }
    let n = clean_text(raw, 64);
    if n.is_empty() { "Unnamed pack".into() } else { n }
}

/// Reads and checks a pack file. `display_name` is the name the phone gave it
/// (it may lack an extension; then the contents decide the kind).
pub fn inspect<R: Read + Seek>(reader: R, size: u64, display_name: &str) -> Result<PackInfo, Refusal> {
    if size == 0 {
        return Err(refuse("empty", "The file is empty."));
    }
    if size > MAX_PACK_BYTES {
        return Err(refuse("too_big", "The file is larger than 512 MB, which is more than Breeze hands to Minecraft."));
    }
    let named = Kind::from_name(display_name);
    let mut zip = zip::ZipArchive::new(reader)
        .map_err(|_| refuse("not_zip", "This is not a Minecraft pack: packs are zip files, and this file is not one."))?;
    if zip.len() > MAX_ENTRIES {
        return Err(refuse("too_many_files", "The pack has more files than Breeze accepts."));
    }

    let mut names = Vec::with_capacity(zip.len());
    let mut unpacked: u64 = 0;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|_| refuse("bad_zip", "The pack file is damaged."))?;
        let n = f.name().replace('\\', "/");
        if n.starts_with('/') || n.split('/').any(|p| p == "..") || n.contains(':') {
            return Err(refuse("unsafe_path", "The pack contains file paths that point outside it, so Breeze will not hand it over."));
        }
        unpacked = unpacked.saturating_add(f.size());
        names.push(n);
    }
    if unpacked > MAX_UNPACKED_BYTES {
        return Err(refuse("too_big_unpacked", "The pack would unpack to more than 2 GB, so Breeze will not hand it over."));
    }

    let depth = |n: &str| n.trim_end_matches('/').matches('/').count();
    let manifests: Vec<String> = names
        .iter()
        .filter(|n| (n.as_str() == "manifest.json" || n.ends_with("/manifest.json")) && depth(n) <= 2)
        .cloned()
        .collect();
    let level_dat = names.iter().any(|n| (n.as_str() == "level.dat" || n.ends_with("/level.dat")) && depth(n) <= 1);
    let nested: Vec<String> = names
        .iter()
        .filter(|n| depth(n) <= 1 && matches!(Kind::from_name(n), Some(Kind::Mcpack) | Some(Kind::Mcworld)))
        .map(|n| clean_text(n.rsplit('/').next().unwrap_or(n), 80))
        .collect();

    let mut packs = Vec::new();
    for m in &manifests {
        let Some(text) = read_entry(&mut zip, m, MAX_MANIFEST_BYTES) else { continue };
        let Some(json) = relaxed_json(&text) else { continue };
        let Some(header) = json.get("header") else { continue };
        let dir = m.strip_suffix("manifest.json").unwrap_or("");
        let raw = header.get("name").and_then(Value::as_str).unwrap_or("");
        let name = pack_name(&mut zip, dir, raw);
        packs.push(PackEntry {
            name,
            version: version_text(header.get("version")),
            kind: module_kind(&json),
            uuid: clean_text(header.get("uuid").and_then(Value::as_str).unwrap_or(""), 40),
        });
    }

    let world_name = if level_dat {
        let lv = names.iter().find(|n| (n.as_str() == "levelname.txt" || n.ends_with("/levelname.txt")) && depth(n) <= 1).cloned();
        lv.and_then(|p| read_entry(&mut zip, &p, 4096)).map(|t| clean_text(t.lines().next().unwrap_or(""), 64)).filter(|s| !s.is_empty())
    } else {
        None
    };

    // What the contents are, whatever the name says.
    let template = packs.iter().any(|p| p.kind == "World template");
    let found = if level_dat && template {
        Some(Kind::Mctemplate)
    } else if level_dat {
        Some(Kind::Mcworld)
    } else if packs.len() > 1 || (!nested.is_empty() && packs.is_empty()) {
        Some(Kind::Mcaddon)
    } else if packs.len() == 1 {
        Some(Kind::Mcpack)
    } else {
        None
    };
    let Some(found) = found else {
        return Err(refuse("no_manifest", "This zip has no Minecraft pack manifest (manifest.json) and no world, so it is not a Bedrock pack. Java Edition packs do not work in Bedrock."));
    };
    let kind = match named {
        // An .mcaddon with a single pack inside is still an add-on file.
        Some(Kind::Mcaddon) if found == Kind::Mcpack => Kind::Mcaddon,
        // A world template is also a world.
        Some(Kind::Mcworld) if found == Kind::Mctemplate => Kind::Mcworld,
        Some(k) if k == found => k,
        Some(k) => {
            return Err(Refusal {
                code: "wrong_kind",
                message: format!("The file is named .{} but holds {}, so Minecraft would not import it.", k.ext(), describe(found)),
            })
        }
        None => found,
    };
    Ok(PackInfo { kind, file_name: safe_file_name(display_name, kind), size, packs, world_name, nested })
}

fn describe(k: Kind) -> &'static str {
    match k {
        Kind::Mcpack => "a single pack",
        Kind::Mcaddon => "several packs",
        Kind::Mcworld => "a world",
        Kind::Mctemplate => "a world template",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, c) in files {
                z.start_file(*n, o).unwrap();
                z.write_all(c.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }
    fn check(bytes: &[u8], name: &str) -> Result<PackInfo, Refusal> {
        inspect(Cursor::new(bytes.to_vec()), bytes.len() as u64, name)
    }
    const RP: &str = r#"{
        // a comment, as many real packs have
        "format_version": 2,
        "header": { "name": "Test Pack", "uuid": "11111111-2222-3333-4444-555555555555", "version": [1, 2, 3], },
        "modules": [ { "type": "resources", "uuid": "x", "version": [1,0,0] } ] /* end */
    }"#;
    const BP: &str = r#"{"format_version":2,"header":{"name":"pack.name","uuid":"b","version":[2,0,0]},"modules":[{"type":"data"}]}"#;

    #[test]
    fn a_resource_pack_with_comments_and_trailing_commas() {
        let info = check(&zip_of(&[("manifest.json", RP), ("pack_icon.png", "x")]), "Test.mcpack").unwrap();
        assert_eq!(info.kind, Kind::Mcpack);
        assert_eq!(info.packs, vec![PackEntry { name: "Test Pack".into(), version: "1.2.3".into(), kind: "Resource pack".into(), uuid: "11111111-2222-3333-4444-555555555555".into() }]);
        assert_eq!(info.file_name, "Test.mcpack");
        assert_eq!(info.title(), "Test Pack 1.2.3");
    }

    #[test]
    fn a_translated_name_is_read_from_the_lang_file() {
        let info = check(&zip_of(&[("BP/manifest.json", BP), ("BP/texts/en_US.lang", "pack.name=Mobs Plus §6Gold\npack.description=x")]), "a.mcpack").unwrap();
        assert_eq!(info.packs[0].name, "Mobs Plus Gold");
        assert_eq!(info.packs[0].kind, "Behaviour pack");
    }

    #[test]
    fn an_addon_with_two_packs_and_a_name_without_extension() {
        let info = check(&zip_of(&[("RP/manifest.json", RP), ("BP/manifest.json", BP)]), "download").unwrap();
        assert_eq!(info.kind, Kind::Mcaddon);
        assert_eq!(info.packs.len(), 2);
        assert_eq!(info.file_name, "download.mcaddon");
    }

    #[test]
    fn an_addon_of_nested_mcpack_files() {
        let info = check(&zip_of(&[("One.mcpack", "zip"), ("Two.mcpack", "zip")]), "Both.mcaddon").unwrap();
        assert_eq!(info.kind, Kind::Mcaddon);
        assert_eq!(info.nested, vec!["One.mcpack", "Two.mcpack"]);
    }

    #[test]
    fn a_world_and_a_template() {
        let w = check(&zip_of(&[("level.dat", "x"), ("levelname.txt", "My World\n"), ("db/CURRENT", "x")]), "w.mcworld").unwrap();
        assert_eq!(w.kind, Kind::Mcworld);
        assert_eq!(w.world_name.as_deref(), Some("My World"));
        let tm = r#"{"header":{"name":"Sky","version":[1,0,0],"uuid":"t"},"modules":[{"type":"world_template"}]}"#;
        let t = check(&zip_of(&[("level.dat", "x"), ("manifest.json", tm)]), "Sky.mctemplate").unwrap();
        assert_eq!(t.kind, Kind::Mctemplate);
    }

    #[test]
    fn refusals() {
        assert_eq!(check(b"not a zip at all", "x.mcpack").unwrap_err().code, "not_zip");
        assert_eq!(check(&zip_of(&[("pack.mcmeta", "{}"), ("assets/a.png", "x")]), "java.mcpack").unwrap_err().code, "no_manifest");
        assert_eq!(check(&zip_of(&[("../evil/manifest.json", RP)]), "x.mcpack").unwrap_err().code, "unsafe_path");
        assert_eq!(check(&zip_of(&[("manifest.json", RP)]), "x.mcworld").unwrap_err().code, "wrong_kind");
        assert_eq!(inspect(Cursor::new(vec![]), 0, "x.mcpack").unwrap_err().code, "empty");
        assert_eq!(inspect(Cursor::new(vec![0u8; 4]), MAX_PACK_BYTES + 1, "x.mcpack").unwrap_err().code, "too_big");
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_name("My Pack (v2).mcpack", Kind::Mcpack), "My Pack (v2).mcpack");
        assert_eq!(safe_file_name("../../x/évil.zip", Kind::Mcpack), "_.._x__vil.zip.mcpack");
        assert_eq!(safe_file_name("...", Kind::Mcworld), "pack.mcworld");
        assert!(safe_file_name(&"a".repeat(300), Kind::Mcaddon).len() <= 88);
    }
}
