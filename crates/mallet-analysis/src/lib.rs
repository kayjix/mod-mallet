//! Mod Mallet's analyses.
//!
//! An analysis looks at the [`Facts`] of a setup and reports [`Finding`]s.
//! Analyses are pure: they depend on `mallet-core` only and never read a
//! file, start a process or use the network (ADR 0004). That keeps them easy
//! to test with hand-written facts, and it is why this crate may not depend
//! on any game or mod manager adapter.
//!
//! To add an analysis: implement [`Analysis`] in a new module and list it in
//! [`all`].

/// The finding with the action of switching its mod off, if the mod is
/// known: what the user can do when a mod breaks the game and no fixed
/// version is at hand.
pub(crate) fn offer_disabling(finding: mallet_core::Finding) -> mallet_core::Finding {
    match finding.provider.clone() {
        Some(mod_ref) => finding.with_action(mallet_core::Action::DisableMod { mod_ref }),
        None => finding,
    }
}

pub mod assessment;
pub mod assets;
pub mod carry;
mod contact;
pub mod crashes;
pub mod dependencies;
pub mod doors;
pub mod duels;
pub mod extender;
pub mod faces;
pub mod foreign_meshes;
mod forest;
pub mod game_rewrite;
pub mod generated;
mod geometry;
pub mod installer;
pub mod knowledge;
pub mod map;
pub mod masters;
pub mod meshes;
pub mod missing_textures;
pub mod navmesh_audit;
mod navmesh_gen;
pub mod navmesh_quality;
pub mod navmesh_repair;
pub mod navmeshes;
pub mod objects;
pub mod path_edits;
pub mod path_repair;
pub mod paths_between;
pub mod paths_buried;
pub mod paths_graft;
pub mod paths_lost;
pub mod paths_origin;
pub mod paths_provenance;
pub mod paths_stacked;
pub mod paths_unlaid;
mod places;
pub mod reachability;
pub mod recommendations;
pub mod removal;
pub mod routes;
pub mod separation;
pub mod setup;
mod spatial;
mod stable;
pub mod stray;
pub mod switched_off;
mod technical;
mod tin;
pub mod versions;
pub mod walkways;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use mallet_core::{Facts, Finding, ModSource};

pub use assets::{AssetIndex, AssetSource};

/// For each script (name in lower case, no ending), the plugins that attach
/// it to a record, as names without ending in lower case, in load order.
/// Read by the engine only for the scripts duels are about.
pub type ScriptOwners = std::collections::HashMap<String, Vec<String>>;

/// What an analysis may look at.
pub struct Context<'a> {
    /// The facts gathered about the setup.
    pub facts: &'a Facts,
    /// The mod manager, for attributing files to mods.
    pub mods: &'a dyn ModSource,
    /// Which loose file or archive the game takes each asset from.
    pub assets: AssetIndex<'a>,
    /// The comparison of placed objects, made when first asked for.
    collisions: OnceLock<objects::Collisions>,
    /// The comparison of doors, made when first asked for.
    doors: OnceLock<doors::DoorGroups>,
    /// The meshes between mods and what they do, made when first asked
    /// for.
    between: OnceLock<navmeshes::Between>,
    /// Where plugins laid paths over each other, made when first asked
    /// for.
    stacked: OnceLock<paths_stacked::Stacked>,
    /// Where mods placed objects without paths, made when first asked
    /// for.
    unlaid: OnceLock<paths_unlaid::Unlaid>,
    /// The mods that duplicate each other, made when first asked for.
    twins: OnceLock<Vec<recommendations::TwinPair>>,
    /// What removing or switching off mods left behind, made when first
    /// asked for.
    removal: OnceLock<removal::Removal>,
}

impl<'a> Context<'a> {
    /// Prepares the context for a set of facts.
    pub fn new(facts: &'a Facts, mods: &'a dyn ModSource) -> Self {
        Self {
            facts,
            mods,
            assets: AssetIndex::new(facts),
            collisions: OnceLock::new(),
            doors: OnceLock::new(),
            between: OnceLock::new(),
            stacked: OnceLock::new(),
            unlaid: OnceLock::new(),
            removal: OnceLock::new(),
            twins: OnceLock::new(),
        }
    }

    /// What removing or switching off mods left behind: missing masters,
    /// which installer option put each plugin in, and the installers whose
    /// chosen options no longer fit. Shared by the analyses of missing
    /// masters and of installers, and the report.
    pub fn removal(&self) -> &removal::Removal {
        self.removal.get_or_init(|| removal::Removal::compute(self))
    }

    /// The meshes that mods replace for each other and what each does to
    /// the game (ADR 0097), shared by the analysis that reports them and
    /// the page of paths: looking at them takes a moment.
    pub fn paths_between(&self) -> &navmeshes::Between {
        self.between.get_or_init(|| navmeshes::compute(self))
    }

    /// Where plugins laid paths over each other, shared by the analysis
    /// that reports it and the page of paths.
    pub fn paths_stacked(&self) -> &paths_stacked::Stacked {
        self.stacked.get_or_init(|| paths_stacked::compute(self))
    }

    /// Where mods placed objects without paths (ADR 0118), shared by the
    /// analysis that reports it and the page of paths.
    pub fn paths_unlaid(&self) -> &paths_unlaid::Unlaid {
        self.unlaid.get_or_init(|| paths_unlaid::compute(self))
    }

    /// Where objects of different mods collide. The comparison takes a
    /// moment, so it is made once and shared by the analysis that reports
    /// it and the map that shows it.
    pub fn collisions(&self) -> &objects::Collisions {
        self.collisions.get_or_init(|| objects::compute(self))
    }

    /// Where doors stand on top of each other (ADR 0067), shared by the
    /// analysis that reports it, the map and the comparison of objects.
    pub fn doors(&self) -> &doors::DoorGroups {
        self.doors.get_or_init(|| doors::compute(self))
    }
}

/// One self-contained check of a setup.
pub trait Analysis: Sync {
    /// A short stable name, used in logs.
    fn id(&self) -> &'static str;

    /// Reports every problem this analysis sees. An analysis that lacks the
    /// facts it needs reports nothing.
    fn run(&self, context: &Context<'_>) -> Vec<Finding>;
}

/// Every analysis Mod Mallet runs.
pub fn all() -> Vec<Box<dyn Analysis>> {
    vec![
        Box::new(setup::SetupProblems),
        Box::new(extender::ExtenderPlugins),
        Box::new(versions::VersionChecks),
        Box::new(masters::MissingMasters),
        Box::new(generated::GeneratedPlugins),
        Box::new(knowledge::KnownRules),
        Box::new(faces::NpcFaces),
        Box::new(installer::InstallerOptions),
        Box::new(removal::OptionsNoLongerFit),
        Box::new(foreign_meshes::ForeignMeshes),
        Box::new(meshes::BypassedRetextures),
        Box::new(missing_textures::MissingTextures),
        Box::new(objects::PlacedObjects),
        Box::new(doors::StackedDoors),
        Box::new(navmeshes::NavmeshConflicts),
        Box::new(paths_stacked::StackedPaths),
        Box::new(paths_unlaid::ObjectsWithoutPaths),
        Box::new(assets::ArchiveOverrides),
        Box::new(crashes::RecentCrashes),
        Box::new(recommendations::WideCollisions),
        Box::new(recommendations::MostlyOverridden),
        Box::new(recommendations::DuplicateMods),
        Box::new(walkways::HiddenWalkways),
        Box::new(switched_off::SwitchedOffButLoaded),
        Box::new(switched_off::SwitchedOffLeftBehind),
        Box::new(game_rewrite::GameRewroteLoadOrder),
        Box::new(stray::StrayPlugins),
    ]
}

/// Runs every analysis and returns the findings in report order: most
/// severe first, then by identity so the order is the same on every run.
pub fn run_all(context: &Context<'_>) -> Vec<Finding> {
    in_report_order(run_each(context, None).into_iter().map(|(_, list)| list))
}

/// The findings of each analysis, by the analysis's [`Analysis::id`],
/// each in the order it reported them, and the analyses in the order of
/// [`all`]. Only the analyses named in `only` run; `None` runs every one. A
/// targeted re-check keeps what the others found before and replaces what
/// these find (ADR 0120).
///
/// The analyses run side by side on as many threads as the machine has
/// cores. They only read the context; what several of them need is made
/// once, by whichever asks first, and the others wait for it. The result
/// does not depend on which thread ran which analysis.
pub fn run_each(context: &Context<'_>, only: Option<&[&str]>) -> Vec<(&'static str, Vec<Finding>)> {
    let every = all();
    let chosen: Vec<&dyn Analysis> = every
        .iter()
        .map(AsRef::as_ref)
        .filter(|analysis| only.is_none_or(|ids| ids.contains(&analysis.id())))
        .collect();
    // The slow ones start first, so that the last to finish is not one that
    // waited for a free thread.
    let mut order: Vec<usize> = (0..chosen.len()).collect();
    order.sort_by_key(|&index| {
        !chosen
            .get(index)
            .is_some_and(|analysis| SLOW.contains(&analysis.id()))
    });
    let slots: Vec<Mutex<Option<Vec<Finding>>>> = chosen.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (Some(analysis), Some(slot)) = (chosen.get(index), slots.get(index)) else {
                continue;
            };
            let found = analysis.run(context);
            *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
        }
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(chosen.len());
    std::thread::scope(|scope| {
        for _ in 1..threads {
            // A thread that cannot be started leaves its share to the others.
            let _ = std::thread::Builder::new()
                .stack_size(WORKER_STACK)
                .spawn_scoped(scope, work);
        }
        work();
    });
    chosen
        .iter()
        .zip(slots)
        .map(|(analysis, slot)| {
            let found = slot
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner)
                .unwrap_or_default();
            (analysis.id(), found)
        })
        .collect()
}

/// The analyses that take seconds on a large setup, started first.
const SLOW: &[&str] = &[
    "navmesh-conflicts",
    "mods-collide-widely",
    "objects-without-paths",
    "placed-objects",
];

/// The stack of a thread that runs analyses.
const WORKER_STACK: usize = 16 * 1024 * 1024;

/// The findings of `lists` in report order, as [`run_all`] returns them.
pub fn in_report_order(lists: impl IntoIterator<Item = Vec<Finding>>) -> Vec<Finding> {
    let mut findings: Vec<Finding> = lists.into_iter().flatten().collect();
    findings
        .sort_by(|a, b| (a.severity, a.confidence, &a.id).cmp(&(b.severity, b.confidence, &b.id)));
    findings
}

/// The analyses whose findings depend on the objects Mod Mallet's patch
/// hides in the game.
pub const DEPEND_ON_HIDDEN_OBJECTS: &[&str] = &["hidden-walkways"];

/// Whether the game takes the file at `path` from where it was read: the
/// loose file if `archive` is `None`, that archive otherwise. A file in an
/// archive that a loose file or a later archive covers is never used.
fn is_used(
    context: &Context<'_>,
    path: &mallet_core::GamePath,
    archive: Option<&mallet_core::GamePath>,
) -> bool {
    let Some(archive) = archive else {
        return true;
    };
    match context.assets.source(path) {
        Some(AssetSource::Archive(index)) => context
            .facts
            .archives
            .get(index)
            .is_some_and(|used| used.path == *archive),
        _ => false,
    }
}

/// Up to `limit` items joined for display, in a stable order.
fn examples<'a>(items: impl IntoIterator<Item = &'a str>, limit: usize) -> String {
    let mut items: Vec<&str> = items.into_iter().collect();
    items.sort_unstable();
    items.dedup();
    items.truncate(limit);
    items.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_are_sorted_unique_and_limited() {
        assert_eq!(examples(["c", "a", "b", "a"], 2), "a, b");
        assert_eq!(examples([], 3), "");
    }

    #[test]
    fn analyses_side_by_side_report_what_one_after_the_other_report() {
        let facts = Facts::default();
        let context = Context::new(&facts, &mallet_core::NoModSource);
        let side_by_side = run_each(&context, None);
        let one_by_one: Vec<_> = all()
            .iter()
            .map(|analysis| {
                (
                    analysis.id(),
                    analysis.run(&Context::new(&facts, &mallet_core::NoModSource)),
                )
            })
            .collect();
        assert_eq!(side_by_side, one_by_one);
        let only = run_each(&context, Some(&["stray-plugins", "placed-objects"]));
        let ids: Vec<_> = only.iter().map(|(id, _)| *id).collect();
        let wanted: Vec<_> = all()
            .iter()
            .map(|analysis| analysis.id())
            .filter(|id| ["stray-plugins", "placed-objects"].contains(id))
            .collect();
        assert_eq!(ids, wanted);
    }
}
