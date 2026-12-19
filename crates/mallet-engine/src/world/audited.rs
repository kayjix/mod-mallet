//! The detector of "Mallet your world": the audit of the navigation meshes
//! (`mallet_analysis::navmesh_audit`) behind the tile engine's interface
//! (ADR 0124).
//!
//! It judges one cell from what the engine hands it: the cell's land, the
//! objects in the cell and the ring around it, the land of the cell and of
//! the ring (a path near the edge of a cell can lie over a neighbour's
//! land), the places characters walk to, and what no cut may come close to
//! (activators, where characters start, markers). Islands are only counted,
//! never flagged.
//!
//! Where the engine also hands it the cell as the game alone has it (the
//! official plugins, no mod), the cell is judged a second time against that
//! and what the game's own version of a mesh has too is left out of the
//! result: damage the game itself has is not blamed on a mod and no repair
//! is offered for it (`CellDetection::inherited` counts what was left out).

use std::collections::HashSet;

use mallet_analysis::navmesh_audit::{
    self, Anchor, CellAudit, Rules, Scene, anchors_of, anchors_of_placed,
};
use mallet_analysis::navmesh_repair::{SlitContext, decide_slits, slit_candidates};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;
use mallet_core::paths_world::ProtectedReason;

use super::detect::{
    CellDetection, CellDetector, CellInput, ClassHit, MeshTriangles, ProtectedHit, SolidObject,
    TriangleClass,
};

/// The detector's version; change it with what it returns.
const VERSION: &str = "audit-6";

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

    /// A detector with other thresholds, for calibrations.
    #[must_use]
    pub fn with_rules(rules: Rules) -> Self {
        Self { rules }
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
        let solids = solid_objects(objects);
        let hidden = hidden_of(&solids);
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

/// The objects that stop characters: what is passable or only drawn does not.
fn solid_objects<'a, 'b>(objects: &'b [SolidObject<'a>]) -> Vec<&'b SolidObject<'a>> {
    objects
        .iter()
        .filter(|solid| !solid.passable && !solid.model.is_some_and(navmesh_audit::is_drawn_only))
        .collect()
}

/// The solid objects as the audit and the slits look at them.
fn hidden_of<'b>(solids: &[&'b SolidObject<'_>]) -> Vec<Hidden<'b>> {
    solids
        .iter()
        .map(|solid| Hidden {
            object: solid.object,
            mesh: solid.mesh.as_deref(),
            bounds: solid.bounds,
            kind: solid.kind,
        })
        .collect()
}

/// How many slits in the paths over roads of `meshes` a repair closes: the
/// same judgement as the place's check makes, with the objects of the cell and
/// its ring.
fn closable_slits(
    input: &CellInput<'_>,
    meshes: &[NavmeshShape],
    land: &[&GroundCell],
    anchors: &[Anchor],
) -> u32 {
    let mut closed = 0usize;
    let mut ground: Option<Vec<GroundCell>> = None;
    for shape in meshes {
        let candidates: Vec<_> = slit_candidates(shape, &input.roads)
            .into_iter()
            .filter(|slit| !slit.triangles().is_empty())
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let ground =
            ground.get_or_insert_with(|| land.iter().map(|cell| (*cell).clone()).collect());
        let solids = solid_objects(&input.objects);
        let hidden = hidden_of(&solids);
        closed += decide_slits(
            shape,
            candidates,
            &SlitContext {
                ground,
                solids: &hidden,
                anchors,
            },
        )
        .closed
        .len();
    }
    u32::try_from(closed).unwrap_or(u32::MAX)
}

/// What no cut may come close to in the cell and its ring: the places
/// characters walk to and what is placed there (activators and trigger boxes,
/// where characters start, markers).
fn anchors_for(input: &CellInput<'_>, place: &Place) -> Vec<Anchor> {
    let mut anchors = anchors_of(input.destinations, place);
    let placed: Vec<_> = input
        .anchors
        .iter()
        .map(|anchor| (*anchor).clone())
        .collect();
    anchors.extend(anchors_of_placed(&placed, place));
    anchors
}

/// The damaged triangles a cut must leave alone, counted by reason.
fn protected_of(audit: &CellAudit) -> Vec<ProtectedHit> {
    let mut told: std::collections::BTreeMap<ProtectedReason, u32> =
        std::collections::BTreeMap::new();
    for mesh in &audit.meshes {
        for (_, reason) in &mesh.protected {
            let count = told.entry(reason.told()).or_insert(0);
            *count = count.saturating_add(1);
        }
    }
    told.into_iter()
        .map(|(reason, count)| ProtectedHit { reason, count })
        .collect()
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
        let anchors = anchors_for(input, &place);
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
            (TriangleClass::Floating, |mesh| mesh.floating.clone()),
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
            protected: protected_of(&audit),
            slits: closable_slits(input, &meshes, &land, &anchors),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::snapshot::PlaceKey;
    use mallet_analysis::navmesh_repair::Roads;

    #[test]
    fn a_cell_without_a_used_mesh_has_nothing_to_find() {
        let place = PlaceKey::World("Tamriel".to_owned());
        let input = CellInput {
            place: &place,
            cell: (0, 0),
            navmeshes: &[],
            ground: None,
            ring_ground: Vec::new(),
            roads: Roads::default(),
            destinations: &[],
            anchors: Vec::new(),
            objects: Vec::new(),
            official: None,
        };
        let found = AuditDetector::new().detect(&input);
        assert_eq!(found, CellDetection::default());
        assert!(!found.flagged());
    }

    fn world_id() -> RecordId {
        RecordId::new("skyrim.esm", 0x3C)
    }

    /// A cell of flat land at height 0 with one used mesh whose four
    /// triangles (more than a fleck) lie 300 units under it.
    fn buried_cell() -> (NavmeshShape, mallet_core::facts::navmeshes::GroundCell) {
        let shape = NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x10),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: mallet_core::facts::objects::Place::Exterior {
                worldspace: world_id(),
            },
            place_name: Some("Tamriel 0,0".to_owned()),
            vertices: vec![
                [1000, 1000, -300],
                [1100, 1000, -300],
                [1000, 1100, -300],
                [1100, 1100, -300],
                [1200, 1000, -300],
                [1200, 1100, -300],
            ],
            triangles: vec![[0, 1, 2], [1, 3, 2], [1, 4, 3], [4, 5, 3]],
            // The four join by shared edges, one stretch.
            edges: {
                use mallet_core::facts::navmeshes::Beyond::{Nothing, Triangle};
                vec![
                    [Nothing, Triangle(1), Nothing],
                    [Triangle(0), Triangle(2), Nothing],
                    [Triangle(1), Triangle(3), Nothing],
                    [Triangle(2), Nothing, Nothing],
                ]
            },
            doors: Vec::new(),
        };
        let ground = mallet_core::facts::navmeshes::GroundCell {
            worldspace: world_id(),
            x: 0,
            y: 0,
            heights: vec![0; 33 * 33],
            water: None,
        };
        (shape, ground)
    }

    fn anchor(
        kind: mallet_core::facts::navmeshes::PlacedAnchorKind,
        position: [i32; 3],
    ) -> mallet_core::facts::navmeshes::PlacedAnchor {
        mallet_core::facts::navmeshes::PlacedAnchor {
            id: RecordId::new("skyrim.esm", 0x500),
            plugin: "Skyrim.esm".to_owned(),
            kind,
            place: mallet_core::facts::objects::Place::Exterior {
                worldspace: world_id(),
            },
            position,
            extent: [0; 3],
        }
    }

    /// Two blocks of two triangles each with a slit of `gap` units between
    /// them, flat at height 0, in the cell (0, 0).
    fn slit_cell(gap: i32) -> NavmeshShape {
        let (left, right) = (1000, 1000 + gap);
        NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x20),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: mallet_core::facts::objects::Place::Exterior {
                worldspace: world_id(),
            },
            place_name: Some("Tamriel 0,0".to_owned()),
            vertices: vec![
                [0, 0, 0],
                [left, 0, 0],
                [left, 500, 0],
                [0, 500, 0],
                [right, 0, 0],
                [right + 1000, 0, 0],
                [right + 1000, 500, 0],
                [right, 500, 0],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
            edges: {
                use mallet_core::facts::navmeshes::Beyond::{Nothing, Triangle};
                vec![
                    [Nothing, Nothing, Triangle(1)],
                    [Triangle(0), Nothing, Nothing],
                    [Nothing, Nothing, Triangle(3)],
                    [Triangle(2), Nothing, Nothing],
                ]
            },
            doors: Vec::new(),
        }
    }

    #[test]
    fn a_slit_over_a_road_flags_the_cell_where_a_repair_closes_it() {
        use mallet_core::facts::navmeshes::PlacedAnchorKind;
        let place = PlaceKey::World("Flat".to_owned());
        let flat = |water: Option<i32>| mallet_core::facts::navmeshes::GroundCell {
            worldspace: world_id(),
            x: 0,
            y: 0,
            heights: vec![0; 33 * 33],
            water,
        };
        let on_road = || {
            let mut roads = Roads::new();
            roads.insert((0, 0), vec![255; 33 * 33]);
            roads
        };
        let detect =
            |gap: i32,
             roads: Roads,
             ground: &mallet_core::facts::navmeshes::GroundCell,
             anchors: Vec<&mallet_core::facts::navmeshes::PlacedAnchor>| {
                let shapes = [slit_cell(gap)];
                AuditDetector::new().detect(&CellInput {
                    place: &place,
                    cell: (0, 0),
                    navmeshes: &shapes,
                    ground: Some(ground),
                    ring_ground: Vec::new(),
                    roads,
                    destinations: &[],
                    anchors,
                    objects: Vec::new(),
                    official: None,
                })
            };
        let dry = flat(None);
        let found = detect(100, on_road(), &dry, Vec::new());
        assert_eq!(found.slits, 1);
        assert!(found.flagged());
        // Off the road, too wide, over water, near an anchor: not closed.
        assert_eq!(detect(100, Roads::new(), &dry, Vec::new()).slits, 0);
        assert_eq!(detect(200, on_road(), &dry, Vec::new()).slits, 0);
        assert_eq!(detect(100, on_road(), &flat(Some(50)), Vec::new()).slits, 0);
        let near = anchor(PlacedAnchorKind::Activator, [1050, 250, 0]);
        let held = detect(100, on_road(), &dry, vec![&near]);
        assert_eq!(held.slits, 0);
        assert!(!held.flagged());
    }

    #[test]
    fn a_buried_triangle_near_an_anchor_stays_found_and_is_told_protected() {
        use mallet_core::facts::navmeshes::PlacedAnchorKind;
        let place = PlaceKey::World("Tamriel".to_owned());
        let (shape, ground) = buried_cell();
        let shapes = [shape];
        let detect = |anchors: Vec<&mallet_core::facts::navmeshes::PlacedAnchor>| {
            AuditDetector::new().detect(&CellInput {
                place: &place,
                cell: (0, 0),
                navmeshes: &shapes,
                ground: Some(&ground),
                ring_ground: Vec::new(),
                roads: Roads::default(),
                destinations: &[],
                anchors,
                objects: Vec::new(),
                official: None,
            })
        };
        // Nothing near: the triangle is cut material and nothing is told.
        let bare = detect(Vec::new());
        assert_eq!(bare.count(TriangleClass::Buried), 4);
        assert_eq!(bare.protected, Vec::new());
        // Each kind of anchor within 256 units tells why it is left alone.
        for (kind, reason) in [
            (PlacedAnchorKind::Activator, ProtectedReason::Activator),
            (PlacedAnchorKind::NpcStart, ProtectedReason::NpcStart),
            (PlacedAnchorKind::SpawnMarker, ProtectedReason::Marker),
            (PlacedAnchorKind::Marker, ProtectedReason::Marker),
        ] {
            let near = anchor(kind, [1040, 1040, -250]);
            let found = detect(vec![&near]);
            assert_eq!(found.count(TriangleClass::Buried), 4, "{kind:?}");
            assert_eq!(
                found.protected,
                vec![ProtectedHit { reason, count: 4 }],
                "{kind:?}"
            );
        }
        // One 100 units to the side and 200 above it is within 256 still.
        let ring = anchor(PlacedAnchorKind::Activator, [1200, 1000, -100]);
        assert_eq!(detect(vec![&ring]).protected.len(), 1);
        // One far away does not, and neither does one 316 units off.
        let high = anchor(PlacedAnchorKind::Activator, [1300, 1000, 0]);
        assert_eq!(detect(vec![&high]).protected, Vec::new());
        let far = anchor(PlacedAnchorKind::Activator, [3000, 3000, 0]);
        assert_eq!(detect(vec![&far]).protected, Vec::new());
    }
}
