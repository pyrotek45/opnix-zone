//! Lives and their worlds, as files. Written beside the old one and only then put in its place, so that
//! a machine that stops in the middle of it takes nothing with it.

use crate::sim::{body::Life, game::WorldSave};
use std::path::{Path, PathBuf};

/// How many lives there is room for.
pub const LIVES: usize = 5;
/// Raised whenever what is written changes.
const VERSION: u32 = 7;
/// The first of which the land is made as it is now, with larger rooms, and garages beside houses.
const SAME_LAND: u32 = 7;
/// Those before it are the same, without what a world has at its end since: read with nothing in it.
const BEFORE: [u32; 6] = [1, 2, 3, 4, 5, 6];
/// More than enough nothing for all of that.
const NOTHING: usize = 128;
const MARK: &[u8; 4] = b"COLD";

/// Somebody, and the world they keep.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    pub life: Life,
    pub world: WorldSave,
}

fn path(dir: &Path, n: usize) -> PathBuf {
    dir.join(format!("life-{}.cold", n + 1))
}

pub fn read(dir: &Path, n: usize) -> Option<Kept> {
    [path(dir, n), path(dir, n).with_extension("before")].iter().find_map(|p| {
        let all = std::fs::read(p).ok()?;
        let all = all.strip_prefix(MARK)?;
        let (version, all) = BEFORE.iter().chain([&VERSION]).find_map(|v| Some((*v, all.strip_prefix(&v.to_le_bytes())?)))?;
        let mut k: Kept = bincode::deserialize(all).ok().or_else(|| { let mut old = all.to_vec(); old.extend([0; NOTHING]); bincode::deserialize(&old).ok() })?;
        if version < SAME_LAND { k.world.after_the_land_changed() }
        k.life.is_whole().then_some(k)
    })
}

pub fn write(dir: &Path, n: usize, k: &Kept) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut all = MARK.to_vec();
    all.extend(VERSION.to_le_bytes());
    all.extend(bincode::serialize(k).map_err(std::io::Error::other)?);
    let (to, new) = (path(dir, n), path(dir, n).with_extension("new"));
    std::fs::write(&new, all)?;
    if to.exists() { std::fs::rename(&to, to.with_extension("before"))?; }
    std::fs::rename(new, to)
}

/// Writes lives down on a thread of its own: a disk takes as long as it likes, and no picture waits for it.
#[derive(Default)]
pub struct Writer {
    at_it: Option<std::thread::JoinHandle<std::io::Result<()>>>,
    /// The last that was given, while the one before it is still being written.
    next: Option<(PathBuf, usize, Kept)>,
}

impl Writer {
    /// Has it written as soon as there is time for it. Of several that wait only the newest is.
    pub fn give(&mut self, dir: PathBuf, n: usize, k: Kept) {
        self.next = Some((dir, n, k));
    }
    /// Looks after it, once a picture. What went wrong with the last one, if something did.
    pub fn look(&mut self) -> Option<std::io::Error> {
        if self.at_it.as_ref().is_some_and(|t| !t.is_finished()) { return None }
        let wrong = self.wait().err();
        if let Some((dir, n, k)) = self.next.take() {
            match std::thread::Builder::new().name("saves".into()).spawn(move || write(&dir, n, &k)) {
                Ok(t) => self.at_it = Some(t),
                Err(e) => return Some(e),
            }
        }
        wrong
    }
    /// Waits until nothing is being written any more. What has not been begun is let go: something newer comes.
    pub fn rest(&mut self) -> std::io::Result<()> {
        self.next = None;
        self.wait()
    }
    fn wait(&mut self) -> std::io::Result<()> {
        self.at_it.take().map_or(Ok(()), |t| t.join().unwrap_or_else(|_| Err(std::io::Error::other("the thread that writes stopped"))))
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.wait();
        if let Some((dir, n, k)) = self.next.take() { let _ = write(&dir, n, &k); }
    }
}

/// Which life was written down last: the one to go on with.
pub fn latest(dir: &Path) -> Option<usize> {
    (0..LIVES).filter_map(|n| Some((std::fs::metadata(path(dir, n)).ok()?.modified().ok()?, n))).max().map(|(_, n)| n)
}

/// Puts a life aside: it can be had back by hand.
pub fn forget(dir: &Path, n: usize) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path(dir, n).with_extension("before"));
    std::fs::rename(path(dir, n), path(dir, n).with_extension("forgotten"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_on_another_thread_is_all_there_in_the_end() {
        let dir = std::env::temp_dir().join(format!("coldstart-writer-{}", std::process::id()));
        let mut w = Writer::default();
        for level in 1..=20 {
            let mut k = Kept { life: Life::new("ROWAN"), world: WorldSave::default() };
            k.life.level = level;
            w.give(dir.clone(), 0, k);
            assert!(w.look().is_none());
        }
        drop(w);
        assert_eq!(read(&dir, 0).map(|k| k.life.level), Some(20));
        std::fs::remove_dir_all(&dir).unwrap();
        // Where nothing can be written it is said, a little later.
        std::fs::write(&dir, b"no folder").unwrap();
        let mut w = Writer::default();
        w.give(dir.clone(), 0, Kept { life: Life::new("ROWAN"), world: WorldSave::default() });
        assert!(w.look().is_none());
        assert!(w.rest().is_err());
        std::fs::remove_file(dir).unwrap();
    }

    #[test]
    fn one_goes_on_with_whoever_was_played_last() {
        use std::time::{Duration, SystemTime};
        let dir = std::env::temp_dir().join(format!("coldstart-latest-{}", std::process::id()));
        assert_eq!(latest(&dir), None);
        let k = Kept { life: Life::new("ROWAN"), world: WorldSave::default() };
        for n in [0, 2, 4] { write(&dir, n, &k).unwrap() }
        for (n, ago) in [(0, 50), (2, 10), (4, 90)] {
            let file = std::fs::File::options().write(true).open(path(&dir, n)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
        }
        assert_eq!(latest(&dir), Some(2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_old_world_forgets_what_has_another_number_now_and_keeps_what_was_built() {
        use crate::{data::recipes::Works, sim::{pastime::{MAST, VAULT}, places::{Changed, Placed, Shut}}};
        let dir = std::env::temp_dir().join(format!("coldstart-land-{}", std::process::id()));
        let built = Placed { id: 3, what: Works::Chest, at: glam::Vec3::ONE, turn: 1, health: 50.0, on: false, heaps: Vec::new(), items: Vec::new() };
        let boards = Shut { open: false, broken: false, boards: 2, health: 90.0 };
        let mut c = Changed { placed: vec![built.clone()], dark: vec![1], cleared: vec![2], taken: vec![0], driven: vec![4], quiet: Some(5), ..Changed::default() };
        c.opened.extend([(0, 1), (7, 2), (VAULT, 3), (MAST, 4)]);
        c.gates.insert(2, boards);
        let only_looted = Changed { opened: [(4, 1)].into(), ..Changed::default() };
        let stash = (vec![4_u16, 5], Vec::new());
        let world = WorldSave { seed: 5, stash: stash.clone(), changed: vec![(glam::IVec2::ONE, c.clone()), (glam::IVec2::ZERO, only_looted)], ..WorldSave::default() };
        let k = Kept { life: Life::new("ROWAN"), world };
        // Of today, nothing is lost.
        write(&dir, 0, &k).unwrap();
        assert_eq!(read(&dir, 0).unwrap().world.changed, k.world.changed);
        // The same, written before.
        let mut old = std::fs::read(path(&dir, 0)).unwrap();
        old[MARK.len()..MARK.len() + 4].copy_from_slice(&(SAME_LAND - 1).to_le_bytes());
        std::fs::write(path(&dir, 0), old).unwrap();
        let w = read(&dir, 0).unwrap().world;
        assert_eq!(w.stash.0, stash.0);
        assert_eq!(w.changed.len(), 1);
        let now = &w.changed[0].1;
        assert_eq!((&now.placed, now.gates.get(&2), &now.driven, now.quiet), (&vec![built], Some(&boards), &c.driven, c.quiet));
        assert_eq!(now.opened.keys().copied().collect::<Vec<_>>(), [VAULT, MAST]);
        assert!(now.dark.is_empty() && now.cleared.is_empty() && now.taken.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_life_comes_back_and_a_broken_file_does_no_harm() {
        let dir = std::env::temp_dir().join(format!("coldstart-test-{}", std::process::id()));
        let mut k = Kept { life: Life::new("ROWAN"), world: WorldSave { seed: 5, ..WorldSave::default() } };
        write(&dir, 0, &k).unwrap();
        k.life.level = 7;
        write(&dir, 0, &k).unwrap();
        assert_eq!(read(&dir, 0).map(|k| (k.life.level, k.world.seed)), Some((7, 5)));
        // Cut off in the middle: the one before it is still there.
        std::fs::write(path(&dir, 0), b"COLD\x02\0\0\0rubbish").unwrap();
        assert_eq!(read(&dir, 0).map(|k| k.life.level), Some(1));
        assert!(read(&dir, 3).is_none());
        // One written before there were embers is read as it was.
        let mut old = MARK.to_vec();
        old.extend(BEFORE[0].to_le_bytes());
        let whole = bincode::serialize(&k).unwrap();
        // 2 + 1 + 2 + 4 bytes, the length of an empty list and 8 more: what is new in version 2. And in
        // version 3 two empty lists and the 12 bytes of a day.
        const NEW: [usize; 2] = [25, 8 + 12 + 8 + LAST];
        // And since then three more empty lists; what is kept of what hands were laid on: five more; and no bed.
        const LAST: usize = 8 + 8 + 8 + 5 * 8 + 1;
        old.extend(&whole[..whole.len() - NEW[0] - NEW[1]]);
        std::fs::write(path(&dir, 2), old).unwrap();
        assert_eq!(read(&dir, 2).map(|k| (k.life.level, k.world.embers, k.world.seed)), Some((7, 0, 5)));
        k.world.embers = 9;
        let mut old = MARK.to_vec();
        old.extend(BEFORE[1].to_le_bytes());
        let whole = bincode::serialize(&k).unwrap();
        old.extend(&whole[..whole.len() - NEW[1]]);
        std::fs::write(path(&dir, 2), old).unwrap();
        assert_eq!(read(&dir, 2).map(|k| (k.world.embers, k.world.hoards.len(), k.world.today.day)), Some((9, 0, 0)));
        k.world.did.push(((1, 2, 3), 4));
        let mut old = MARK.to_vec();
        old.extend(VERSION.to_le_bytes());
        let whole = bincode::serialize(&k).unwrap();
        old.extend(&whole[..whole.len() - LAST]);
        std::fs::write(path(&dir, 2), old).unwrap();
        assert_eq!(read(&dir, 2).map(|k| (k.world.embers, k.world.did, k.world.lying.len(), k.world.boarded.len())), Some((9, vec![((1, 2, 3), 4)], 0, 0)));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
