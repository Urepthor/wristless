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
pub const BUILTIN: &[(&str, &str, &str)] = builtin!("pill", "mono", "classic", "rings", "flip", "words", "terminal");

pub const FACES_MD: &str = include_str!("../assets/FACES.md");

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
}

#[derive(Deserialize)]
struct Meta {
    name: Option<String>,
    #[serde(default)]
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    vars: toml::Table,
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
        if !svg_src.contains("<svg") {
            return Err("face.svg does not contain an <svg> element".into());
        }
        Ok(Face {
            id: id.to_string(),
            name: meta.name.unwrap_or_else(|| id.to_string()),
            author: meta.author,
            description: meta.description,
            dir,
            template: Template::parse(svg_src),
            vars,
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
    /// Faces that failed to load: (folder name, error).
    pub errors: Vec<(String, String)>,
}

impl Library {
    pub fn load(user_dir: &Path) -> Library {
        let mut faces: Vec<Face> = BUILTIN.iter().map(|(id, t, s)| Face::parse(id, t, s, None).expect("built-in face is valid")).collect();
        let mut errors = Vec::new();
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(user_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("face.svg").is_file())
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
        Library { faces, errors }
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

/// Make sure the faces folder exists and holds an up-to-date FACES.md guide.
pub fn ensure_faces_dir(user_dir: &Path) {
    let _ = std::fs::create_dir_all(user_dir);
    let guide = user_dir.join("FACES.md");
    if std::fs::read_to_string(&guide).ok().as_deref() != Some(FACES_MD) {
        let _ = std::fs::write(guide, FACES_MD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_parse() {
        for (id, t, s) in BUILTIN {
            let f = Face::parse(id, t, s, None).unwrap();
            for name in f.template.names() {
                let known = crate::clock::TOKENS.iter().any(|(t, _)| *t == name) || f.vars.iter().any(|v| v.key == name);
                assert!(known, "face {id} uses unknown placeholder {{{name}}}");
            }
        }
    }
}
