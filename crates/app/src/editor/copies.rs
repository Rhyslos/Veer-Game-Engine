//! Copies of saved entities in the editor: grafting each copy's file into
//! it when a level opens (`expand`), working out what a copy has as its
//! own when the level saves (`own_parts`), placing a copy dragged from the
//! Library (`Editor::place_copy`), and saving an entity out of a level as
//! an entity file (`Editor::save_as_entity_file`). The engine's side is in
//! `game::copies`.

use super::Editor;
use crate::library::{AssetId, Library};
use game::World;
use game::copies::{Link, Part};
use game::world::{EntityId, Transform};

/// The saved entity file with ID `file`, read, its tile maps filled in and
/// its own copies grafted in; nothing, saying why, if it can't be. Files
/// in `visiting` are being read already: one of them again would be a
/// file holding a copy of itself.
pub(super) fn file_world(
    library: &Library,
    file: &str,
    visiting: &mut Vec<String>,
) -> Result<(World, EntityId), String> {
    let path = AssetId::parse(file)
        .and_then(|id| library.get(&id))
        .map(|entry| library.root().join(&entry.path))
        .ok_or("its file isn't in the Library")?;
    let name = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if visiting.iter().any(|v| v == file) {
        return Err(format!("{name} would hold a copy of itself"));
    }
    let mut world = crate::level_file::read(&path).map_err(|why| format!("{name}: {why}"))?;
    super::tile_files::fill(&mut world, library);
    visiting.push(file.to_string());
    let problems = expand(&mut world, library, visiting);
    visiting.pop();
    if let Some(why) = problems.into_iter().next() {
        return Err(why);
    }
    let top = only_top(&world).ok_or_else(|| format!("{name} doesn't hold one entity"))?;
    Ok((world, top))
}

/// The one entity at the top of `world`, if it has exactly one.
fn only_top(world: &World) -> Option<EntityId> {
    let mut tops = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        .map(|(id, _)| id);
    let top = tops.next()?;
    tops.next().is_none().then_some(top)
}

/// Grafts each copy in `world` from its file. What went wrong, a line each
/// (a copy whose file is gone stays as it is, with only what it has).
pub(super) fn expand(
    world: &mut World,
    library: &Library,
    visiting: &mut Vec<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for copy in world.copies() {
        let Some(link) = world.get(copy).and_then(|e| e.link.clone()) else {
            continue;
        };
        match file_world(library, &link.file, visiting) {
            Ok((file, top)) => {
                world.graft(&file, top, copy);
            }
            Err(why) => {
                let name = world.get(copy).map(|e| e.name.clone()).unwrap_or_default();
                problems.push(format!("{name}, a copy: {why}"));
            }
        }
    }
    problems
}

/// Works out, for each copy in `world`, the parts it has as its own: those
/// that differ from its file's.
pub(super) fn own_parts(world: &mut World, library: &Library) {
    for copy in world.copies() {
        let Some(file) = world
            .get(copy)
            .and_then(|e| e.link.as_ref())
            .map(|l| l.file.clone())
        else {
            continue;
        };
        let Ok((file_world, top)) = file_world(library, &file, &mut Vec::new()) else {
            // A file that can't be read: what it had is kept.
            continue;
        };
        let (Some(mine), Some(theirs)) = (world.get(copy), file_world.get(top)) else {
            continue;
        };
        let own: Vec<Part> = Part::ALL
            .into_iter()
            .filter(|part| match part {
                Part::Look => mine.look != theirs.look,
                Part::Tiles => mine.tiles != theirs.tiles,
                Part::Collider => mine.collider != theirs.collider,
                Part::Camera => {
                    mine.camera.map(|c| (c.active, c.dead_zone, c.smoothing))
                        != theirs.camera.map(|c| (c.active, c.dead_zone, c.smoothing))
                }
                Part::Parallax => mine.parallax != theirs.parallax,
            })
            .collect();
        if let Some(link) = world.get_mut(copy).and_then(|e| e.link.as_mut()) {
            link.own = own;
        }
    }
}

impl Editor {
    /// The ID of the open entity file, if what's open is one saved in the
    /// Library.
    fn open_file_id(&self) -> Option<String> {
        let library = self.library.as_ref()?;
        let path = self.path.as_ref()?;
        let relative = path.strip_prefix(library.root()).ok()?;
        let relative = relative.to_string_lossy().replace('\\', "/");
        library
            .at(&relative)?
            .id
            .as_ref()
            .map(|id| id.as_str().to_string())
    }

    /// Places a copy of the saved entity `dragged` at `place`, picked: one
    /// undo step. Refused, saying why, when it would hold a copy of itself.
    pub(super) fn place_copy(&mut self, dragged: &super::library_panel::Dragged, place: [f32; 2]) {
        let (Some(id), Some(library)) = (&dragged.id, &self.library) else {
            return;
        };
        let file = id.as_str().to_string();
        // An entity file can't hold a copy of itself, nor of anything that
        // holds one of it.
        let mut visiting: Vec<String> = self.open_file_id().into_iter().collect();
        let (file_world, top) = match file_world(library, &file, &mut visiting) {
            Ok(found) => found,
            Err(why) => {
                self.message = Some(format!("Couldn't place {}: {why}", dragged.name));
                return;
            }
        };
        let name = if self.world.iter().any(|(_, e)| e.name == dragged.name) {
            super::selection::next_free_name(&self.world, &dragged.name)
        } else {
            dragged.name.clone()
        };
        let copy = self.world.spawn(&name, Transform::at(place));
        if let (Some(entity), Some(theirs)) = (self.world.get_mut(copy), file_world.get(top)) {
            entity.local.rotation = theirs.local.rotation;
            entity.local.scale = theirs.local.scale;
            entity.local.flip_x = theirs.local.flip_x;
            entity.link = Some(Link {
                file,
                own: Vec::new(),
            });
        }
        self.world.graft(&file_world, top, copy);
        self.put_under_the_top(copy);
        let step = format!("Place {name}");
        self.commit(&step);
        self.selection.only(copy);
        self.message = Some(step);
    }

    /// Saves the entity `id`, with its children, as an entity file in the
    /// Library's open folder, named after it, and makes it a copy of the
    /// file where it stands: one undo step.
    pub(super) fn save_as_entity_file(&mut self, id: EntityId) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        if entity.in_copy {
            self.message = Some(format!(
                "{} comes from a copy's file: open that file to save part of it",
                entity.name
            ));
            return;
        }
        let name = entity.name.clone();
        let folder = self.library_folder().to_string();
        let Some(library) = &mut self.library else {
            self.message =
                Some("Saving an entity file needs a Library: choose a folder first".to_string());
            return;
        };
        // The entity and its children, as a world of their own: at its
        // middle, turned, sized and facing as it is.
        let mut alone = World::default();
        let top = alone.spawn(&name, Transform::default());
        if let Some(made) = alone.get_mut(top)
            && let Some(entity) = self.world.get(id)
        {
            made.local = Transform {
                position: [0.0, 0.0],
                ..entity.local
            };
            made.look.clone_from(&entity.look);
            made.tiles.clone_from(&entity.tiles);
            made.collider.clone_from(&entity.collider);
            made.camera = entity.camera;
            made.parallax = entity.parallax;
            made.link.clone_from(&entity.link);
        }
        let mut mapped = std::collections::BTreeMap::new();
        mapped.insert(id, top);
        let mut waiting: Vec<(EntityId, EntityId)> = self
            .world
            .get(id)
            .map(|e| e.children().iter().rev().map(|c| (*c, top)).collect())
            .unwrap_or_default();
        while let Some((child, parent)) = waiting.pop() {
            let Some(entity) = self.world.get(child) else {
                continue;
            };
            if entity.in_copy {
                continue;
            }
            let made = alone.spawn_child(parent, &entity.name, entity.local);
            if let Some(copy) = alone.get_mut(made) {
                copy.look.clone_from(&entity.look);
                copy.tiles.clone_from(&entity.tiles);
                copy.collider.clone_from(&entity.collider);
                copy.camera = entity.camera;
                copy.parallax = entity.parallax;
                copy.link.clone_from(&entity.link);
            }
            mapped.insert(child, made);
            waiting.extend(entity.children().iter().rev().map(|c| (*c, made)));
        }
        for made in mapped.values() {
            if let Some(camera) = alone.get_mut(*made).and_then(|e| e.camera.as_mut()) {
                camera.follows = camera.follows.and_then(|f| mapped.get(&f).copied());
                camera.stay_inside = camera.stay_inside.and_then(|m| mapped.get(&m).copied());
            }
        }
        let extension = crate::level_file::ENTITY_EXTENSION;
        let mut file_name = format!("{name}.{extension}");
        let mut n = 2;
        while library.root().join(&folder).join(&file_name).exists() {
            file_name = format!("{name} {n}.{extension}");
            n += 1;
        }
        let full = library.root().join(&folder).join(&file_name);
        if let Err(why) = crate::level_file::save(&full, &alone) {
            self.message = Some(format!("Couldn't save {file_name}: {why}"));
            return;
        }
        library.rescan();
        let relative = if folder.is_empty() {
            file_name.clone()
        } else {
            format!("{folder}/{file_name}")
        };
        let Some(file) = library
            .at(&relative)
            .and_then(|e| e.id.as_ref())
            .map(|i| i.as_str().to_string())
        else {
            self.message = Some(format!("Saved {file_name}, but the Library didn't find it"));
            return;
        };
        // Where it stands, it's now a copy of the file: its children the
        // file's.
        if let Some(entity) = self.world.get_mut(id) {
            entity.link = Some(Link {
                file,
                own: Vec::new(),
            });
        }
        for child in mapped.keys().filter(|c| **c != id) {
            if let Some(entity) = self.world.get_mut(*child) {
                entity.in_copy = true;
            }
        }
        let step = format!("Save {name} as an entity file");
        self.commit(&step);
        self.message = Some(format!("Saved {file_name}: {name} is now a copy of it"));
    }
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
