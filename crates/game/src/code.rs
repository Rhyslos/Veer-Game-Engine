//! Components written in code (roadmap step 36): a plain `module` in a
//! project's `.vr` files, put on an entity with its fields' values chosen in
//! the editor and saved with the entity.
//!
//! - A [`Component`] is a module's name and the values saved for its fields,
//!   each kept loosely as a level file writes it ([`Saved`]) and read by the
//!   field's type when the game starts, so a value saved for a field since
//!   renamed, removed or changed to another type is kept, not lost
//!   ([`problems`] says which).
//! - A project's code is every `.vr` file in its folder, loaded together
//!   through a hidden first file that imports each ([`root`]), so every
//!   module in them, exported or not, can be put on an entity.
//! - What each module offers ([`Module`], [`Field`], [`Type`]) comes from
//!   Veer's own `veer info`, without running anything ([`modules`]).

use std::collections::{BTreeMap, BTreeSet};

/// A value saved for a field, as a level file writes it. Which of Veer's
/// types it is comes from the field it's for: a [`Saved::Text`] is words
/// for a `string` and an option's path for a state (`Idle`,
/// `Combat.Melee`); [`Saved::Numbers`] is a `Vector2`'s two or a
/// `Colour`'s four (red, green, blue, alpha, each 0 to 1).
#[derive(Debug, Clone, PartialEq)]
pub enum Saved {
    /// A whole number.
    Int(i64),
    /// A number.
    Float(f64),
    /// True or false.
    Bool(bool),
    /// Words, or an option's path.
    Text(String),
    /// A vector's or a colour's numbers.
    Numbers(Vec<f64>),
}

/// A module written in code, put on an entity: the module's name and the
/// values chosen for its fields; a field with none starts as its code says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Component {
    /// The module, as written in its file.
    pub module: String,
    /// Values chosen in the editor, by field name.
    pub values: BTreeMap<String, Saved>,
}

impl Component {
    /// The module `module`, every field as its code starts it.
    pub fn new(module: &str) -> Self {
        Self {
            module: module.to_string(),
            values: BTreeMap::new(),
        }
    }
}

/// The hidden first file a project's code is loaded through: it imports
/// everything each of the project's files exports, which loads them all.
pub const ROOT: &str = "(the project's code)";

/// The most `.vr` files a project's code is loaded from.
pub const MAX_FILES: usize = 1_000;

/// The text of the hidden first file for a project's `.vr` files, each
/// named as Veer names it (`player`, `enemies/goblin`).
pub fn root(files: &[String]) -> String {
    let mut text = String::new();
    for file in files {
        text.push_str(&format!("import all from \"{file}\";\n"));
    }
    text.push_str("end\n");
    text
}

/// A `.vr` file's path in the project (`enemies/goblin.vr`) as Veer names
/// it (`enemies/goblin`), or `None` for a path Veer can't import: Veer's
/// own rule, letters, digits, `_`, `-`, spaces and `.` in each name, and no
/// `..` or empty folder.
pub fn veer_name(path: &str) -> Option<String> {
    let name = path.strip_suffix(".vr")?;
    let good = |part: &str| {
        !part.is_empty()
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ' | '.'))
    };
    name.split('/').all(good).then(|| name.to_string())
}

/// What a field holds, as the editor shows and saves it.
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    /// An `int`.
    Int,
    /// A `float`.
    Float,
    /// A `bool`.
    Bool,
    /// A `string`.
    Text,
    /// A `Vector2`.
    Vector2,
    /// A `Colour`.
    Colour,
    /// One of a state's options.
    Option {
        /// The state's name.
        state: String,
        /// Each option's path, in order.
        options: Vec<String>,
    },
    /// Anything else (an array, a module, an entity…), set in code only:
    /// its type as Veer writes it.
    Other(String),
}

impl Type {
    /// Whether `saved` is a value of this type.
    pub fn fits(&self, saved: &Saved) -> bool {
        match (self, saved) {
            (Type::Int, Saved::Int(_)) | (Type::Bool, Saved::Bool(_)) => true,
            (Type::Float, Saved::Float(x)) => x.is_finite(),
            (Type::Float, Saved::Int(_)) => true,
            (Type::Text, Saved::Text(_)) => true,
            (Type::Vector2, Saved::Numbers(n)) => n.len() == 2 && n.iter().all(|x| x.is_finite()),
            (Type::Colour, Saved::Numbers(n)) => {
                n.len() == 4 && n.iter().all(|x| (0.0..=1.0).contains(x))
            }
            (Type::Option { options, .. }, Saved::Text(path)) => options.contains(path),
            _ => false,
        }
    }

    /// The value a field of this type starts with when its code gives it
    /// none written out plainly: 0, false, no words, `[0, 0]`, white, the
    /// state's first option.
    pub fn plain_start(&self) -> Option<Saved> {
        Some(match self {
            Type::Int => Saved::Int(0),
            Type::Float => Saved::Float(0.0),
            Type::Bool => Saved::Bool(false),
            Type::Text => Saved::Text(String::new()),
            Type::Vector2 => Saved::Numbers(vec![0.0, 0.0]),
            Type::Colour => Saved::Numbers(vec![1.0, 1.0, 1.0, 1.0]),
            Type::Option { options, .. } => Saved::Text(options.first()?.clone()),
            Type::Other(_) => return None,
        })
    }

    /// Whether the editor can show and set it.
    pub fn is_shown(&self) -> bool {
        !matches!(self, Type::Other(_))
    }
}

/// A module's field, as Properties shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Its name, as written.
    pub name: String,
    /// What it holds.
    pub ty: Type,
    /// Its starting value when its code writes it out plainly; `None` when
    /// it's worked out from other values.
    pub start: Option<Saved>,
    /// Its range, from its hints: a slider keeps a value inside it.
    pub range: Option<(f64, f64)>,
    /// What it's for, from its hints.
    pub tip: Option<String>,
    /// The heading it's under, from its hints.
    pub group: Option<String>,
}

/// A module that can be put on an entity: a plain `module` in one of the
/// project's files.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Its name, as written.
    pub name: String,
    /// Its file, as shown (`player.vr`).
    pub file: String,
    /// Its line in that file.
    pub line: usize,
    /// Its fields Properties shows (not private or static), in the order
    /// written, those it gets with `like` first.
    pub fields: Vec<Field>,
}

impl Module {
    /// Its field called `name`.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// Every module the files numbered `ours` in `info` offer as components:
/// their plain (not `single`) modules, each with its fields, sorted by
/// name. The library's modules and the hidden first file's aren't among
/// them.
pub fn modules(info: &veer::info::Info, ours: &BTreeSet<usize>) -> Vec<Module> {
    let defs = &info.definitions;
    let by_id: BTreeMap<usize, &veer::info::Definition> = defs.iter().map(|d| (d.id, d)).collect();
    let mut found: Vec<Module> = defs
        .iter()
        .filter(|d| d.kind == "module" && !d.single && ours.contains(&d.at.file))
        .map(|d| Module {
            name: d.name.clone(),
            file: info.files.get(d.at.file).cloned().unwrap_or_default(),
            line: d.at.line,
            fields: d
                .members
                .iter()
                .filter(|m| m.kind == "field" && !m.private && !m.is_static)
                .filter_map(|m| by_id.get(&m.definition?))
                .map(|f| field_of(f, defs))
                .collect(),
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name).then(a.file.cmp(&b.file)));
    found
}

/// A field's definition as Properties shows it.
fn field_of(def: &veer::info::Definition, defs: &[veer::info::Definition]) -> Field {
    let ty = type_of(&def.ty, defs);
    let start = match &def.start {
        Some(Some(start)) => saved_start(start, &ty),
        _ => None,
    };
    let range = def.hints.range.as_ref().and_then(|(low, high)| {
        let low: f64 = low.parse().ok()?;
        let high: f64 = high.parse().ok()?;
        (low.is_finite() && high.is_finite() && low <= high).then_some((low, high))
    });
    Field {
        name: def.name.clone(),
        ty,
        start,
        range,
        tip: def.hints.tip.clone(),
        group: def.hints.group.clone(),
    }
}

/// The type Veer writes as `ty`, for the editor.
fn type_of(ty: &str, defs: &[veer::info::Definition]) -> Type {
    match ty {
        "int" => return Type::Int,
        "float" => return Type::Float,
        "bool" => return Type::Bool,
        "string" => return Type::Text,
        "Vector2" => return Type::Vector2,
        "Colour" => return Type::Colour,
        _ => {}
    }
    let state = defs.iter().find(|d| d.kind == "state" && d.name == ty);
    match state {
        Some(state) => Type::Option {
            state: ty.to_string(),
            options: defs
                .iter()
                .filter(|d| d.kind == "option" && d.inside == Some(state.id))
                .filter_map(|d| d.path.clone())
                .collect(),
        },
        None => Type::Other(ty.to_string()),
    }
}

/// A plain starting value as the editor saves it, if it fits the type.
fn saved_start(start: &veer::info::start::Start, ty: &Type) -> Option<Saved> {
    use veer::info::start::Start;
    let saved = match start {
        Start::Int(digits) => match ty {
            Type::Float => Saved::Float(digits.parse().ok()?),
            _ => Saved::Int(digits.parse().ok()?),
        },
        Start::Float(x) => Saved::Float(*x),
        Start::Bool(b) => Saved::Bool(*b),
        Start::Text(t) => Saved::Text(t.clone()),
        Start::Vector2(v) => Saved::Numbers(v.to_vec()),
        Start::Colour(c) => Saved::Numbers(c.to_vec()),
        Start::Option { option, .. } => Saved::Text(option.clone()),
        Start::BigInt(_) | Start::Nothing | Start::Vector3(_) | Start::Rotation(_) => {
            return None;
        }
    };
    ty.fits(&saved).then_some(saved)
}

/// A mistake in the game's code, found before it runs: its file as shown
/// (`player.vr`, or [`ROOT`]), its line and what's wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeMistake {
    /// Its file, as shown.
    pub file: String,
    /// Its line in that file.
    pub line: usize,
    /// What's wrong, in Veer's words.
    pub words: String,
}

/// Checks a program whose first file is `text` (shown as `shown`: `scene.vr`,
/// or [`ROOT`] for a project's), with game code's `library` and the game's
/// `others` files (each named as Veer imports it, with its text), as the
/// game will run it: its mistakes, and the modules its files other than
/// the library and the hidden first file offer as components.
pub fn check(
    text: &str,
    shown: &str,
    others: &[(String, String)],
    library: &str,
) -> (Vec<CodeMistake>, Vec<Module>) {
    let files = || {
        let mut files = veer::project::InMemory::default();
        files
            .files
            .insert(crate::bridge::LIBRARY.to_string(), library.to_string());
        for (name, text) in others {
            files.files.insert(name.clone(), text.clone());
        }
        files
    };
    let name = veer_main_name(shown);
    let built = veer::project::translate_hosted(
        shown,
        name,
        text,
        &mut files(),
        false,
        &crate::bridge::host(),
    );
    let mistakes = match &built.result {
        Ok(_) => Vec::new(),
        Err(found) => found
            .iter()
            .map(|m| CodeMistake {
                file: built.names.get(m.pos.file).cloned().unwrap_or_default(),
                line: m.pos.line,
                words: m.message.clone(),
            })
            .collect(),
    };
    let info = veer::info::gather(shown, name, text, &mut files());
    let library_shown = format!("{}.vr", crate::bridge::LIBRARY);
    let ours = info
        .files
        .iter()
        .enumerate()
        .filter(|(_, f)| **f != library_shown && f.as_str() != ROOT)
        .map(|(n, _)| n)
        .collect();
    (mistakes, modules(&info, &ours))
}

/// The name Veer is given for a program's first file, shown as `shown`.
pub fn veer_main_name(shown: &str) -> &str {
    if shown == ROOT {
        "(root)"
    } else {
        shown.strip_suffix(".vr").unwrap_or(shown)
    }
}

/// Something wrong with a component, for Problems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// No module of its name is in the project's code.
    NoModule,
    /// A value is saved for a field the module no longer has.
    NoField(String),
    /// A value is saved that the field can no longer hold.
    Misfit(String),
}

impl Trouble {
    /// What's wrong in words, for the component `module` on `entity`.
    pub fn words(&self, entity: &str, module: &str) -> String {
        match self {
            Trouble::NoModule => format!(
                "{entity} has the component {module}, but no file of the game's code has a \
                 module called {module}: it isn't put on {entity} while playing. Rename it in \
                 the code back, or remove the component."
            ),
            Trouble::NoField(field) => format!(
                "{entity}'s {module} keeps a value for {field}, which {module} no longer has: \
                 the value waits, in case the field comes back. Forget it on the card if it \
                 was renamed or removed for good."
            ),
            Trouble::Misfit(field) => format!(
                "{entity}'s {module} keeps a value for {field} that {field} can no longer \
                 hold, so it starts as its code says. Set it again, or forget the old value \
                 on the card."
            ),
        }
    }
}

/// What's wrong with `component`, given the project's `modules`.
pub fn troubles(component: &Component, modules: &[Module]) -> Vec<Trouble> {
    let Some(module) = modules.iter().find(|m| m.name == component.module) else {
        return vec![Trouble::NoModule];
    };
    component
        .values
        .iter()
        .filter_map(|(name, saved)| match module.field(name) {
            None => Some(Trouble::NoField(name.clone())),
            Some(field) if !field.ty.fits(saved) => Some(Trouble::Misfit(name.clone())),
            Some(_) => None,
        })
        .collect()
}

/// The values to give `component` as its module is put on an entity: each
/// saved value its field can hold, by name, with the field's type.
pub fn values_for<'m>(component: &Component, module: &'m Module) -> Vec<(&'m Field, Saved)> {
    module
        .fields
        .iter()
        .filter_map(|field| {
            let saved = component.values.get(&field.name)?;
            field.ty.fits(saved).then(|| (field, saved.clone()))
        })
        .collect()
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
