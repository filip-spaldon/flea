// One disk or server shown at two mount points: a path below one can be the same file as a path below the other.
// Ids match within one mount, so only an action and a job that reach the two sides of a pair are in doubt.
use super::walk::export_of;
use super::{Act, Place};
use crate::backend::mountinfo::{MountRef, MountTable};
use std::path::Path;

pub(super) type Pairs<'a> = Vec<(&'a Path, &'a Path)>;

pub(super) fn pairs(table: &MountTable) -> Pairs<'_> {
    let all: Vec<_> = table.mounts().map(|m| (m, export_of(m))).collect();
    let mut found = Vec::new();
    for (at, (a, export)) in all.iter().enumerate() {
        for (b, other) in &all[at + 1..] {
            if a.mount() != b.mount() && (same_folders(*a, *b) || (export.is_some() && export == other)) {
                found.push((a.mount(), b.mount()));
            }
        }
    }
    found
}

// A bind mount or a second subvolume mount: the same filesystem, and one root holds the other.
fn same_folders(a: MountRef<'_>, b: MountRef<'_>) -> bool {
    let btrfs = a.fstype() == "btrfs" && b.fstype() == "btrfs" && !a.source().is_empty() && a.source() == b.source();
    (a.majmin() == b.majmin() || btrfs) && (a.root().starts_with(b.root()) || b.root().starts_with(a.root()))
}

pub(super) fn meets(pairs: &Pairs<'_>, act: &Act, place: &Place, group: Option<&[&Path]>, table: &MountTable) -> bool {
    let on = |dir: &Path, mount: &Path| table.enclosing_raw(dir).is_none_or(|e| e.mount() == mount);
    let acts = |mount: &Path| {
        act.local.as_ref().is_some_and(|(_, dir, _)| on(dir, mount))
            || act.mounts.iter().any(|key| key.mount == mount)
            || mount.ancestors().any(|at| act.touched.contains(at))
    };
    // A whole target folder may be filled, and a source is read with every mount below it.
    let jobs = |mount: &Path| match place {
        Place::Remote(key, _) => key.mount == mount,
        Place::Local(_, job, _) => {
            on(job, mount)
                || mount.strip_prefix(job).is_ok_and(|below| {
                    let first = below.components().next().map(|c| c.as_os_str());
                    group.is_none_or(|items| items.iter().any(|item| item.file_name() == first))
                })
        }
    };
    pairs.iter().any(|(a, b)| (acts(a) && jobs(b)) || (acts(b) && jobs(a)))
}
