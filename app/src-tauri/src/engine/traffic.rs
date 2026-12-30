//! How much goes over the network and the disks now, for the system monitor: read once a second and only while a control
//! shows it ([`wanted`]); nothing is opened before the first time one does.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Asked for this lately, it is read; a control that shows a value asks each time it is drawn, once a second.
const ASKED_FOR: Duration = Duration::from_secs(5);

static NET: Mutex<Option<Instant>> = Mutex::new(None);
static DISK: Mutex<Option<Instant>> = Mutex::new(None);

pub fn want_net() {
    *NET.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

pub fn want_disk() {
    *DISK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}

fn wanted(what: &Mutex<Option<Instant>>) -> bool {
    what.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < ASKED_FOR)
}

/// In and out: down and up in megabits, read and written in megabytes, a second.
pub type Both = (f32, f32);

/// What each link counted since it came up: bytes in and out, by a number of its own.
type Counts = HashMap<u64, (u64, u64)>;

/// The busiest link each way. Not their sum: a tunnel's (VPN) traffic goes over the card beneath it once more.
fn busiest(last: &Counts, now: &Counts) -> (u64, u64) {
    now.iter().filter_map(|(link, n)| last.get(link).map(|l| (n.0.saturating_sub(l.0), n.1.saturating_sub(l.1)))).fold((0, 0), |a, b| (a.0.max(b.0), a.1.max(b.1)))
}

#[derive(Default)]
pub struct Traffic {
    links: Option<(Counts, Instant)>,
    disks: Option<(sysinfo::Disks, Instant)>,
    #[cfg(windows)]
    cards: Option<(Vec<u64>, Instant)>,
    #[cfg(not(windows))]
    networks: Option<sysinfo::Networks>,
}

/// The whole list takes the processor 2 ms, a card of it 0.15: read once in this time, for a card that came since.
#[cfg(windows)]
const LOOK_AGAIN: Duration = Duration::from_secs(30);

/// The cards that carried something, each once: Windows lists every card again for each filter on it.
#[cfg(windows)]
fn cards() -> Option<Vec<u64>> {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    const LOOPBACK: u32 = 24;
    // `FilterInterface` in MIB_IF_ROW2's flags
    const FILTER: u8 = 2;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: the system fills the pointer with a table of its own, read here and given back.
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let used = rows.iter().filter(|r| r.Type != LOOPBACK && r.InterfaceAndOperStatusFlags._bitfield & FILTER == 0 && (r.InOctets > 0 || r.OutOctets > 0));
        let cards = used.map(|r| r.InterfaceLuid.Value).collect();
        FreeMibTable(table as _);
        Some(cards)
    }
}

impl Traffic {
    /// None: nobody looks, or it is the first reading (a rate needs two).
    pub fn read(&mut self) -> (Option<Both>, Option<Both>) {
        (if wanted(&NET) { self.net() } else { self.forget_net() }, if wanted(&DISK) { self.disk() } else { self.forget_disk() })
    }

    fn forget_net(&mut self) -> Option<Both> {
        self.links = None;
        #[cfg(windows)]
        {
            self.cards = None;
        }
        #[cfg(not(windows))]
        {
            self.networks = None;
        }
        None
    }

    fn forget_disk(&mut self) -> Option<Both> {
        self.disks = None;
        None
    }

    fn net(&mut self) -> Option<Both> {
        let now = self.count()?;
        let was = self.links.replace((now.clone(), Instant::now()));
        let (last, at) = was?;
        let (down, up) = busiest(&last, &now);
        let per = |bytes: u64| (bytes as f64 * 8.0 / 1e6 / at.elapsed().as_secs_f64().max(0.1)) as f32;
        Some((per(down), per(up)))
    }

    #[cfg(windows)]
    fn count(&mut self) -> Option<Counts> {
        use windows::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};
        if self.cards.as_ref().is_none_or(|(_, at)| at.elapsed() > LOOK_AGAIN) {
            self.cards = Some((cards()?, Instant::now()));
        }
        let one = |luid: &u64| {
            let mut row = MIB_IF_ROW2::default();
            row.InterfaceLuid.Value = *luid;
            // SAFETY: one row of ours, filled for the card its number says.
            unsafe { GetIfEntry2(&mut row) }.is_ok().then_some((*luid, (row.InOctets, row.OutOctets)))
        };
        Some(self.cards.iter().flat_map(|(cards, _)| cards).filter_map(one).collect())
    }

    #[cfg(not(windows))]
    fn count(&mut self) -> Option<Counts> {
        use std::hash::{Hash, Hasher};
        let networks = self.networks.get_or_insert_with(sysinfo::Networks::new);
        networks.refresh(true);
        let id = |name: &str| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            name.hash(&mut h);
            h.finish()
        };
        Some(networks.iter().filter(|(name, _)| !name.starts_with("lo")).map(|(name, n)| (id(name), (n.total_received(), n.total_transmitted()))).collect())
    }

    fn disk(&mut self) -> Option<Both> {
        let only = sysinfo::DiskRefreshKind::nothing().with_io_usage();
        let Some((disks, at)) = &mut self.disks else {
            self.disks = Some((sysinfo::Disks::new_with_refreshed_list_specifics(only), Instant::now()));
            return None;
        };
        disks.refresh_specifics(false, only);
        let per = |bytes: u64| (bytes as f64 / 1e6 / at.elapsed().as_secs_f64().max(0.1)) as f32;
        // one disk that stands in two places (a Linux with btrfs) counts once; on Windows the name is only a label
        let mut seen = std::collections::HashSet::new();
        let each = disks.iter().filter(|d| cfg!(windows) || seen.insert(d.name().to_os_string()));
        let (read, written) = each.map(|d| d.usage()).fold((0, 0), |a, u| (a.0 + u.read_bytes, a.1 + u.written_bytes));
        let both = (per(read), per(written));
        *at = Instant::now();
        Some(both)
    }
}

/// A rate as people read it: `3.4`, `84`, and from a thousand on the next unit.
pub fn rate(v: f32, units: [&'static str; 2]) -> (String, &'static str) {
    match v {
        v if v >= 999.5 => (format!("{:.1}", v / 1000.0), units[1]),
        v if (0.05..9.95).contains(&v) => (format!("{v:.1}"), units[0]),
        v => (format!("{}", v.round() as i64), units[0]),
    }
}

pub const NET_UNITS: [&str; 2] = ["Mb/s", "Gb/s"];
pub const DISK_UNITS: [&str; 2] = ["MB/s", "GB/s"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_link_counts_once() {
        // a card, a bridge over it that carries the same, a tunnel over it, one that came up only now
        let last = Counts::from([(1, (1000, 100)), (2, (1000, 100)), (3, (0, 0))]);
        let now = Counts::from([(1, (9000, 300)), (2, (9000, 300)), (3, (7800, 150)), (4, (1_000_000, 0))]);
        assert_eq!(busiest(&last, &now), (8000, 200));
        assert_eq!(busiest(&now, &last), (0, 0), "a count that began anew is no traffic");
    }

    #[test]
    fn rates_read_short() {
        let says = |v: f32| rate(v, NET_UNITS);
        assert_eq!((says(0.01), says(3.44), says(9.96), says(84.4)), (("0".into(), "Mb/s"), ("3.4".into(), "Mb/s"), ("10".into(), "Mb/s"), ("84".into(), "Mb/s")));
        assert_eq!((says(999.0), says(999.9), says(2360.0)), (("999".into(), "Mb/s"), ("1.0".into(), "Gb/s"), ("2.4".into(), "Gb/s")));
    }

    #[test]
    fn nothing_is_read_until_a_control_asks() {
        let mut t = Traffic::default();
        assert_eq!(t.read(), (None, None));
        assert!(t.links.is_none() && t.disks.is_none());
    }

    /// What a reading costs and says here: `cargo test --release -p hubdeck traffic_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn traffic_cost() {
        let mut t = Traffic::default();
        let first = Instant::now();
        t.net();
        println!("network, first: {:?}", first.elapsed());
        let first = Instant::now();
        t.disk();
        println!("disks, first: {:?}", first.elapsed());
        for _ in 0..3 {
            std::thread::sleep(Duration::from_secs(1));
            let a = Instant::now();
            let net = t.net();
            let (b, a) = (Instant::now(), a.elapsed());
            let disk = t.disk();
            println!("network {a:?} {net:?}, disks {:?} {disk:?}", b.elapsed());
        }
    }
}
