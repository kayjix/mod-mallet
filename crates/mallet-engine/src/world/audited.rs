//! The detector of "Mallet your world": the audit of the navigation meshes
//! (`mallet_analysis::navmesh_audit`) behind the tile engine's interface
//! (ADR 0124).
//!
//! It judges one cell from what the engine hands it: the cell's land, the
//! objects in the cell and the ring around it, and the places characters
//! walk to. The land of the cells around is not part of the input, so a
//! triangle that lies over a neighbour's land is "no land known" and is not
//! cut. Islands are only counted, never flagged.

use std::collections::HashSet;

use mallet_analysis::navmesh_audit::{self, Rules, Scene, anchors_of};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::NavmeshShape;

use super::detect::{
    CellDetection, CellDetector, CellInput, ClassHit, MeshTriangles, TriangleClass,
};

/// The detector's version; change it with what it returns.
const VERSION: &str = "audit-1";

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
}

impl CellDetector for AuditDetector {
    fn version(&self) -> &str {
        VERSION
    }

    #[allow(clippy::too_many_lines)]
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
        let solids: Vec<&super::detect::SolidObject<'_>> = input
            .objects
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
        let natural: HashSet<&RecordId> = solids
            .iter()
            .filter(|solid| {
                solid
                    .model
                    .is_some_and(mallet_game_bethesda::objects::model_is_natural)
            })
            .map(|solid| &solid.object.id)
            .collect();
        let ground: &[_] = input.ground.map_or(&[], std::slice::from_ref);
        let scene = Scene::new(
            &place,
            ground,
            &hidden,
            &|object| natural.contains(&object.object.id),
            &self.rules,
        );
        let anchors = anchors_of(input.destinations, &place);
        let audit = navmesh_audit::audit_cell(
            &scene,
            &navmesh_audit::CellInput {
                meshes: &meshes,
                official: None,
                anchors: &anchors,
            },
        );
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
            destinations: &[],
            objects: Vec::new(),
        };
        let found = AuditDetector::new().detect(&input);
        assert_eq!(found, CellDetection::default());
        assert!(!found.flagged());
    }
}
