//! Putting a module on an entity, with the values chosen in the editor for
//! its fields (`Given`), handed to Veer before its `init` runs.

use veer::mlua::{self, Lua, Value};

use super::ScriptError;

/// A value chosen in the editor for a field, ready for `host.rs`: the
/// field's name, what it holds as Veer names it, and the value.
#[derive(Debug, Clone)]
pub(super) struct Given {
    name: String,
    kind: String,
    value: GivenValue,
}

#[derive(Debug, Clone)]
enum GivenValue {
    Number(f64),
    Bool(bool),
    Text(String),
    Numbers(Vec<f64>),
}

impl Given {
    /// `saved` for the field `name` of type `ty`, or `None` for a type the
    /// editor doesn't set.
    pub(super) fn of(
        name: String,
        ty: &crate::code::Type,
        saved: crate::code::Saved,
    ) -> Option<Self> {
        use crate::code::{Saved, Type};
        let kind = match ty {
            Type::Int => "int",
            Type::Float => "float",
            Type::Bool => "bool",
            Type::Text => "string",
            Type::Vector2 => "Vector2",
            Type::Colour => "Colour",
            Type::Option { state, .. } => state.as_str(),
            Type::Other(_) => return None,
        }
        .to_string();
        let value = match saved {
            Saved::Int(n) => GivenValue::Number(n as f64),
            Saved::Float(x) => GivenValue::Number(x),
            Saved::Bool(b) => GivenValue::Bool(b),
            Saved::Text(t) => GivenValue::Text(t),
            Saved::Numbers(list) => GivenValue::Numbers(list),
        };
        Some(Self { name, kind, value })
    }
}

/// The values chosen for a module's fields, as `host.rs`'s `put_on`
/// takes them: `{ { name, kind, value }, … }`.
pub(super) fn given_table(lua: &Lua, given: &[Given]) -> Result<mlua::Table, ScriptError> {
    let made = (|| -> mlua::Result<mlua::Table> {
        let all = lua.create_table()?;
        for one in given {
            let value = match &one.value {
                GivenValue::Number(x) => Value::Number(*x),
                GivenValue::Bool(b) => Value::Boolean(*b),
                GivenValue::Text(t) => Value::String(lua.create_string(t)?),
                GivenValue::Numbers(list) => {
                    Value::Table(lua.create_sequence_from(list.iter().copied())?)
                }
            };
            all.push(lua.create_sequence_from([
                Value::String(lua.create_string(&one.name)?),
                Value::String(lua.create_string(&one.kind)?),
                value,
            ])?)?;
        }
        Ok(all)
    })();
    Ok(made?)
}
