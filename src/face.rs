//! Watch faces: a folder with `face.svg` (SVG with `{placeholders}`) and `face.toml` (name + options).
//! Built-in faces are compiled into the program; folders in the user's faces directory are added
//! (and override a built-in with the same folder name).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::template::Template;

macro_rules! builtin {
    ($($id:literal),*) => {
        &[$(($id, include_str!(concat!("../assets/faces/", $id, "/face.toml")), include_str!(concat!("../assets/faces/", $id, "/face.svg")))),*]
    };
}

/// (id, face.toml, face.svg)
pub const BUILTIN: &[(&str, &str, &str)] = builtin!(
    "pill",
    "mono",
    "classic",
    "rings",
    "flip",
    "words",
    "terminal",
    "segment",
    "binary",
    "solar",
    "progress",
    "vibes",
    "weekend",
    "melty",
    "sky",
    "countdown",
    "focus",
    "chrono"
);

/// The badge that shows a timer on clocks whose face has no timer design (overridable: a
/// `timer-badge` folder in the faces folder).
pub const BADGE: (&str, &str) = (include_str!("../assets/timer-badge/face.toml"), include_str!("../assets/timer-badge/face.svg"));
pub const BADGE_ID: &str = "timer-badge";

pub const FACES_MD: &str = include_str!("../assets/FACES.md");
pub const HOWTO_MD: &str = include_str!("../assets/HOW-TO-MAKE-FACES.md");

#[derive(Debug, Clone, PartialEq)]
pub enum VarKind {
    Color,
    Number { min: f64, max: f64 },
    Text,
}

#[derive(Debug, Clone)]
pub struct Var {
    pub key: String,
    pub label: String,
    pub kind: VarKind,
    pub default: String,
}

#[derive(Debug, Clone)]
pub struct Face {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    /// Folder for user faces (used to resolve images and fonts); `None` for built-ins.
    pub dir: Option<PathBuf>,
    pub template: Template,
    pub vars: Vec<Var>,
    /// `[computed]` values from face.toml, evaluated in order on every redraw.
    pub computed: Vec<(String, crate::expr::Expr)>,
    /// The face draws timers and stopwatches itself (it uses `{timer…}` placeholders).
    pub uses_timer: bool,
}

#[derive(Deserialize)]
struct Meta {
    name: Option<String>,
    /// Minimum Wristless version the face needs, e.g. "0.2" (faces using {if}, {=} or [computed]).
    requires: Option<String>,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    vars: toml::Table,
    #[serde(default)]
    computed: toml::Table,
}

#[derive(Deserialize)]
struct VarSpec {
    #[serde(rename = "type", default)]
    kind: String,
    default: toml::Value,
    label: Option<String>,
    min: Option<f64>,
    max: Option<f64>,
}

impl Face {
    pub fn parse(id: &str, toml_src: &str, svg_src: &str, dir: Option<PathBuf>) -> Result<Face, String> {
        let meta: Meta = toml::from_str(toml_src).map_err(|e| format!("face.toml: {e}"))?;
        if let Some(req) = &meta.requires
            && version_tuple(env!("CARGO_PKG_VERSION")) < version_tuple(req)
        {
            return Err(format!(
                "this face needs Wristless {req} or newer (you have {}). Update from github.com/Urepthor/wristless",
                env!("CARGO_PKG_VERSION")
            ));
        }
        let mut vars = Vec::new();
        for (key, spec) in meta.vars {
            let spec: VarSpec = spec.try_into().map_err(|e| format!("face.toml [vars] {key}: {e}"))?;
            let default = match &spec.default {
                toml::Value::String(s) => s.clone(),
                toml::Value::Integer(i) => i.to_string(),
                toml::Value::Float(f) => crate::template::fmt_num(*f),
                toml::Value::Boolean(b) => b.to_string(),
                other => return Err(format!("face.toml [vars] {key}: unsupported default {other}")),
            };
            let kind = match spec.kind.as_str() {
                "color" | "colour" => VarKind::Color,
                "number" => VarKind::Number { min: spec.min.unwrap_or(0.0), max: spec.max.unwrap_or(100.0) },
                _ => VarKind::Text,
            };
            vars.push(Var { label: spec.label.unwrap_or_else(|| key.clone()), key, kind, default });
        }
        let mut computed = Vec::new();
        for (key, value) in meta.computed {
            let src = value.as_str().ok_or(format!("face.toml [computed] {key}: put the expression in quotes"))?;
            let e = crate::expr::Expr::parse(src).map_err(|e| format!("face.toml [computed] {key}: {e}"))?;
            computed.push((key, e));
        }
        if !svg_src.contains("<svg") {
            return Err("face.svg does not contain an <svg> element".into());
        }
        let template = Template::parse(svg_src).map_err(|e| format!("face.svg {e}"))?;
        let mut names: Vec<&str> = template.names().into_iter().collect();
        computed.iter().for_each(|(_, e)| e.idents(&mut names));
        let uses_timer = names.iter().any(|n| n.starts_with("timer"));
        Ok(Face {
            id: id.to_string(),
            name: meta.name.unwrap_or_else(|| id.to_string()),
            author: meta.author,
            description: meta.description,
            dir,
            template,
            vars,
            computed,
            uses_timer,
        })
    }

    pub fn load_dir(dir: &Path) -> Result<Face, String> {
        let id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let svg = std::fs::read_to_string(dir.join("face.svg")).map_err(|e| format!("face.svg: {e}"))?;
        let toml_src = std::fs::read_to_string(dir.join("face.toml")).unwrap_or_default();
        Face::parse(&id, &toml_src, &svg, Some(dir.to_path_buf()))
    }

    /// The face's variable values with the clock's overrides applied.
    pub fn var_values(&self, overrides: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        self.vars.iter().map(|v| (v.key.clone(), overrides.get(&v.key).cloned().unwrap_or_else(|| v.default.clone()))).collect()
    }

    /// Font files shipped inside the face folder.
    pub fn font_files(&self) -> Vec<PathBuf> {
        let Some(dir) = &self.dir else { return vec![] };
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| matches!(e.to_ascii_lowercase().to_str(), Some("ttf" | "otf" | "ttc"))))
            .collect()
    }
}

pub struct Library {
    pub faces: Vec<Face>,
    /// Draws timers on clocks whose face has no timer design.
    pub badge: Face,
    /// Faces that failed to load: (folder name, error).
    pub errors: Vec<(String, String)>,
}

impl Library {
    pub fn load(user_dir: &Path) -> Library {
        let mut faces: Vec<Face> = BUILTIN.iter().map(|(id, t, s)| Face::parse(id, t, s, None).expect("built-in face is valid")).collect();
        let mut errors = Vec::new();
        let mut badge = Face::parse(BADGE_ID, BADGE.0, BADGE.1, None).expect("built-in badge is valid");
        let own_badge = user_dir.join(BADGE_ID);
        if own_badge.join("face.svg").is_file() {
            match Face::load_dir(&own_badge) {
                Ok(f) => badge = f,
                Err(e) => errors.push((BADGE_ID.to_string(), e)),
            }
        }
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(user_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("face.svg").is_file() && !p.ends_with(BADGE_ID))
            .collect();
        dirs.sort();
        for dir in dirs {
            match Face::load_dir(&dir) {
                Ok(face) => match faces.iter_mut().find(|f| f.id == face.id) {
                    Some(existing) => *existing = face,
                    None => faces.push(face),
                },
                Err(e) => errors.push((dir.file_name().unwrap_or_default().to_string_lossy().to_string(), e)),
            }
        }
        Library { faces, badge, errors }
    }

    pub fn get(&self, id: &str) -> &Face {
        self.faces.iter().find(|f| f.id == id).unwrap_or(&self.faces[0])
    }

    pub fn error_for(&self, id: &str) -> Option<&str> {
        self.errors.iter().find(|(n, _)| n == id).map(|(_, e)| e.as_str())
    }

    /// A cheap fingerprint of the faces folder (names + modification times), polled to hot-reload.
    pub fn fingerprint(user_dir: &Path) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for entry in std::fs::read_dir(user_dir).into_iter().flatten().flatten() {
            let path = entry.path();
            path.hash(&mut h);
            for file in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                file.path().hash(&mut h);
                if let Ok(t) = file.metadata().and_then(|m| m.modified()) {
                    t.hash(&mut h);
                }
            }
        }
        h.finish()
    }
}

/// "0.2" -> (0, 2, 0). Missing or non-numeric parts count as 0.
fn version_tuple(v: &str) -> (u32, u32, u32) {
    let mut parts = v.trim().trim_start_matches('v').split('.').map(|p| p.trim().parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// Make sure the faces folder exists and holds up-to-date guides (for AI and for humans).
pub fn ensure_faces_dir(user_dir: &Path) {
    let _ = std::fs::create_dir_all(user_dir);
    for (file, text) in [("FACES.md", FACES_MD), ("HOW-TO-MAKE-FACES.md", HOWTO_MD)] {
        let path = user_dir.join(file);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// Copy a face into the user's faces folder so it can be edited by hand. Returns the new face id.
pub fn make_editable_copy(face: &Face, user_dir: &Path) -> std::io::Result<String> {
    let base = format!("{}-copy", face.id);
    let id = (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
        .find(|id| !user_dir.join(id).exists())
        .expect("a free folder name");
    let dest = user_dir.join(&id);
    std::fs::create_dir_all(&dest)?;
    match &face.dir {
        Some(dir) => {
            for entry in std::fs::read_dir(dir)?.flatten() {
                if entry.path().is_file() {
                    std::fs::copy(entry.path(), dest.join(entry.file_name()))?;
                }
            }
        }
        None => {
            let (_, toml_src, svg_src) = BUILTIN.iter().find(|(i, ..)| *i == face.id).ok_or(std::io::ErrorKind::NotFound)?;
            std::fs::write(dest.join("face.toml"), toml_src)?;
            std::fs::write(dest.join("face.svg"), svg_src)?;
        }
    }
    // Give the copy its own name so it's easy to tell apart in menus.
    let toml_path = dest.join("face.toml");
    let text = std::fs::read_to_string(&toml_path).unwrap_or_default();
    let new_name = format!("name = \"{} (my copy)\"", face.name.replace('"', "'"));
    let mut renamed = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            if !renamed && l.trim_start().starts_with("name") && l.contains('=') {
                renamed = true;
                new_name.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !renamed {
        lines.insert(0, new_name);
    }
    std::fs::write(
        &toml_path,
        lines.join(
            "
",
        ) + "
",
    )?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_a_newer_version() {
        assert!(Face::parse("x", "requires = \"0.1\"", "<svg/>", None).is_ok());
        let err = Face::parse("x", "requires = \"99.0\"", "<svg/>", None).unwrap_err();
        assert!(err.contains("needs Wristless 99.0 or newer"), "{err}");
        assert!(version_tuple("0.10.1") > version_tuple("0.9"));
    }

    #[test]
    fn editable_copy() {
        let dir = std::env::temp_dir().join(format!("wristless-copy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let lib = Library::load(&dir);
        let first = make_editable_copy(lib.get("classic"), &dir).unwrap();
        let second = make_editable_copy(lib.get("classic"), &dir).unwrap();
        assert_eq!((first.as_str(), second.as_str()), ("classic-copy", "classic-copy-2"));
        let lib = Library::load(&dir);
        assert!(lib.errors.is_empty(), "{:?}", lib.errors);
        assert_eq!(lib.get("classic-copy").name, "Classic (my copy)");
        assert_eq!(lib.get("classic-copy").vars.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builtins_parse() {
        let badge = ("timer-badge", BADGE.0, BADGE.1);
        for (id, t, s) in BUILTIN.iter().chain([&badge]) {
            let f = Face::parse(id, t, s, None).unwrap();
            for name in f.template.names() {
                let known = crate::clock::TOKENS.iter().chain(crate::timer::TOKENS).any(|(t, _)| *t == name)
                    || f.vars.iter().any(|v| v.key == name)
                    || f.computed.iter().any(|(k, _)| k == name);
                assert!(known, "face {id} uses unknown placeholder {{{name}}}");
            }
        }
    }
}
