//! The detector of "Mallet your world": the audit of the navigation meshes
//! (`mallet_analysis::navmesh_audit`) behind the tile engine's interface
//! (ADR 0124).
//!
//! It judges one cell from what the engine hands it: the cell's land, the
//! objects in the cell and the ring around it, the land of the cell and of
//! the ring (a path near the edge of a cell can lie over a neighbour's
//! land), and the places characters walk to. Islands are only counted,
//! never flagged.
//!
//! Where the engine also hands it the cell as the game alone has it (the
//! official plugins, no mod), the cell is judged a second time against that
//! and what the game's own version of a mesh has too is left out of the
//! result: damage the game itself has is not blamed on a mod and no repair
//! is offered for it (`CellDetection::inherited` counts what was left out).

use std::collections::HashSet;

use mallet_analysis::navmesh_audit::{self, Anchor, CellAudit, Rules, Scene, anchors_of};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;

use super::detect::{
    CellDetection, CellDetector, CellInput, ClassHit, MeshTriangles, SolidObject, TriangleClass,
};

/// The detector's version; change it with what it returns.
const VERSION: &str = "audit-3";

/// See the module.
#[derive(Debug, Default, Clone)]
pub struct AuditDetector {
    rules: Rules,
}

impl AuditDetector {
    /// A detector with the audit's thresholds.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The audit of `meshes` against the land `ground` and the `objects` of
    /// a scene.
    fn audit(
        &self,
        place: &Place,
        ground: &[&GroundCell],
        objects: &[SolidObject<'_>],
        meshes: &[NavmeshShape],
        anchors: &[Anchor],
    ) -> CellAudit {
        let solids: Vec<&SolidObject<'_>> = objects
            .iter()
            .filter(|solid| {
                !solid.passable && !solid.model.is_some_and(navmesh_audit::is_drawn_only)
            })
            .collect();
        let hidden: Vec<Hidden<'_>> = solids
            .iter()
            .map(|solid| Hidden {
                object: solid.object,
                mesh: solid.mesh.as_deref(),
                bounds: solid.bounds,
                kind: solid.kind,
            })
            .collect();
        // Landscape, and outside the shells of ruins, are no solids to lie
        // inside of (see `navmesh_audit::is_ruin_shell`).
        let outside = matches!(place, Place::Exterior { .. });
        let natural: HashSet<&RecordId> = solids
            .iter()
            .filter(|solid| {
                solid.model.is_some_and(|model| {
                    mallet_game_bethesda::objects::model_is_natural(model)
                        || (outside && navmesh_audit::is_ruin_shell(model))
                })
            })
            .map(|solid| &solid.object.id)
            .collect();
        let ground: Vec<GroundCell> = ground.iter().map(|cell| (*cell).clone()).collect();
        let scene = Scene::new(
            place,
            &ground,
            &hidden,
            &|object| natural.contains(&object.object.id),
            &self.rules,
        );
        navmesh_audit::audit_cell(
            &scene,
            &navmesh_audit::CellInput {
                meshes,
                official: None,
                anchors,
            },
        )
    }
}

impl CellDetector for AuditDetector {
    fn version(&self) -> &str {
        VERSION
    }

    fn detect(&self, input: &CellInput<'_>) -> CellDetection {
        let meshes: Vec<NavmeshShape> = input
            .navmeshes
            .iter()
            .filter(|shape| shape.used)
            .cloned()
            .collect();
        let Some(first) = meshes.first() else {
            return CellDetection::default();
        };
        let place = first.place.clone();
        let anchors = anchors_of(input.destinations, &place);
        let land: Vec<&GroundCell> = input
            .ground
            .into_iter()
            .chain(input.ring_ground.iter().copied())
            .collect();
        let mut audit = self.audit(&place, &land, &input.objects, &meshes, &anchors);
        let mut inherited = 0;
        // Only a cell with something flagged needs the game's own version:
        // what it has too is the game's.
        if audit.is_damaged()
            && let Some(official) = &input.official
        {
            let versions: Vec<NavmeshShape> =
                official.navmeshes.iter().map(|m| (*m).clone()).collect();
            let known_land: Vec<&GroundCell> = official
                .ground
                .into_iter()
                .chain(official.ring_ground.iter().copied())
                .collect();
            let known = self.audit(&place, &known_land, &official.objects, &versions, &anchors);
            let before = audit.buried() + audit.inside();
            audit = audit.without_inherited(&meshes, &versions, &known);
            inherited = before.saturating_sub(audit.buried() + audit.inside());
        }
        let mut hits = Vec::new();
        for (class, pick) in [
            (
                TriangleClass::Buried,
                (|mesh: &navmesh_audit::MeshAudit| mesh.buried.clone())
                    as fn(&navmesh_audit::MeshAudit) -> Vec<u32>,
            ),
            (TriangleClass::InObject, |mesh| mesh.inside.clone()),
            (TriangleClass::NotJudged, |mesh| mesh.not_judged.clone()),
        ] {
            let mut found: Vec<MeshTriangles> = Vec::new();
            for mesh in &audit.meshes {
                let triangles = pick(mesh);
                let Some(shape) = meshes.get(mesh.mesh) else {
                    continue;
                };
                if triangles.is_empty() {
                    continue;
                }
                found.push(MeshTriangles {
                    navmesh: shape.id.to_string(),
                    plugin: shape.plugin.to_lowercase(),
                    triangles,
                });
            }
            found.sort_by(|a, b| (&a.navmesh, &a.plugin).cmp(&(&b.navmesh, &b.plugin)));
            let count: usize = found.iter().map(|mesh| mesh.triangles.len()).sum();
            if count > 0 {
                hits.push(ClassHit {
                    class,
                    count: u32::try_from(count).unwrap_or(u32::MAX),
                    meshes: found,
                });
            }
        }
        let islands = audit.small_islands();
        if islands > 0 {
            let mut found: Vec<MeshTriangles> = Vec::new();
            for island in audit.islands.iter().filter(|island| island.small) {
                if let Some(shape) = meshes.get(island.mesh) {
                    found.push(MeshTriangles {
                        navmesh: shape.id.to_string(),
                        plugin: shape.plugin.to_lowercase(),
                        triangles: island.triangles.clone(),
                    });
                }
            }
            let count: usize = found.iter().map(|mesh| mesh.triangles.len()).sum();
            hits.push(ClassHit {
                class: TriangleClass::Island,
                count: u32::try_from(count).unwrap_or(u32::MAX),
                meshes: found,
            });
        }
        CellDetection {
            judged: u32::try_from(audit.triangles()).unwrap_or(u32::MAX),
            hits,
            components: u32::try_from(audit.islands.len()).unwrap_or(u32::MAX),
            closed_components: u32::try_from(islands).unwrap_or(u32::MAX),
            inherited: u32::try_from(inherited).unwrap_or(u32::MAX),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::snapshot::PlaceKey;

    #[test]
    fn a_cell_without_a_used_mesh_has_nothing_to_find() {
        let place = PlaceKey::World("Tamriel".to_owned());
        let input = CellInput {
            place: &place,
            cell: (0, 0),
            navmeshes: &[],
            ground: None,
            ring_ground: Vec::new(),
            destinations: &[],
            objects: Vec::new(),
            official: None,
        };
        let found = AuditDetector::new().detect(&input);
        assert_eq!(found, CellDetection::default());
        assert!(!found.flagged());
    }
}
