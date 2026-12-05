//! Research-archive recorder (spec "Research archive"). The engine thread hands top-of-book changes and
//! 1-second depth snapshots to [`Recorder::record`], which never blocks: a bounded channel feeds a writer
//! thread that appends CSV rows to hourly gzip segments under `RMX_ARCHIVE_DIR`:
//!
//! `<dir>/<bbo|depth>/<YYYY-MM-DD>/<HH>-<first ts ms>.csv.gz` (`.part` while it is being written).
//!
//! The UTC day of a row's `ts` picks the directory, so a day is its directory's segments in name order.
//! The site's `exchange.archive` job concatenates a finished day behind a header member, uploads it to R2,
//! verifies it and records it in `exchange_archive`; [`prune`] then deletes the day here. Only what the
//! public feed already shows is recorded: the best bid/ask as of each 50 ms book batch, and the top 10
//! levels the book endpoint returns.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use rmx_core::{Price, Qty, SymbolId, Ts, INSTRUMENTS};

use crate::fmt::{cents, dec};

/// Book levels per side in a depth row.
pub const DEPTH_LEVELS: usize = 10;
/// Records the channel holds while the disk is slow; past it records are dropped and counted.
pub const QUEUE: usize = 16_384;
/// Datasets this recorder writes, by [`Rec::dataset`] index.
pub const DATASETS: [&str; 2] = ["bbo", "depth"];
const HOUR_MS: Ts = 3_600_000;
const DAY_MS: Ts = 86_400_000;
/// A segment whose hour ended this long ago (wall clock) is finished even if no newer row arrived.
const CLOSE_GRACE_MS: Ts = 60_000;

pub type Level = (Price, Qty);

#[derive(Debug, Clone, PartialEq)]
pub enum Rec {
    /// Best bid and ask after a book batch changed them; `None` is an empty side.
    Bbo {
        ts: Ts,
        symbol: SymbolId,
        bid: Option<Level>,
        ask: Option<Level>,
    },
    /// Top [`DEPTH_LEVELS`] levels per side, best first.
    Depth {
        ts: Ts,
        symbol: SymbolId,
        bids: Vec<Level>,
        asks: Vec<Level>,
    },
}

/// `ts,symbol,bid,bid_qty,ask,ask_qty`
pub const BBO_HEADER: &str = "ts,symbol,bid,bid_qty,ask,ask_qty";

/// `ts,symbol,bid1,bid1_qty,...,bid10,bid10_qty,ask1,ask1_qty,...,ask10,ask10_qty`
pub fn depth_header() -> String {
    let mut h = String::from("ts,symbol");
    for side in ["bid", "ask"] {
        for i in 1..=DEPTH_LEVELS {
            h.push_str(&format!(",{side}{i},{side}{i}_qty"));
        }
    }
    h
}

impl Rec {
    pub fn dataset(&self) -> usize {
        match self {
            Rec::Bbo { .. } => 0,
            Rec::Depth { .. } => 1,
        }
    }

    pub fn ts(&self) -> Ts {
        match self {
            Rec::Bbo { ts, .. } | Rec::Depth { ts, .. } => *ts,
        }
    }

    /// Appends the CSV row (with its newline). Prices as "123.45", quantities with the instrument's decimals,
    /// an absent level as two empty fields.
    pub fn line(&self, out: &mut String) {
        let (ts, symbol) = match self {
            Rec::Bbo { ts, symbol, .. } | Rec::Depth { ts, symbol, .. } => (*ts, *symbol),
        };
        let inst = &INSTRUMENTS[symbol.0 as usize];
        let level = |out: &mut String, l: Option<&Level>| match l {
            Some((p, q)) => {
                out.push(',');
                out.push_str(&cents(*p));
                out.push(',');
                out.push_str(&dec(*q as i128, inst.qty_decimals));
            }
            None => out.push_str(",,"),
        };
        out.push_str(&ts.to_string());
        out.push(',');
        out.push_str(inst.symbol);
        match self {
            Rec::Bbo { bid, ask, .. } => {
                level(out, bid.as_ref());
                level(out, ask.as_ref());
            }
            Rec::Depth { bids, asks, .. } => {
                for side in [bids, asks] {
                    for i in 0..DEPTH_LEVELS {
                        level(out, side.get(i));
                    }
                }
            }
        }
        out.push('\n');
    }
}

/// `YYYY-MM-DD` of the UTC day holding `ts`.
pub fn day_str(ts: Ts) -> String {
    // Civil-from-days (Howard Hinnant).
    let z = ts.div_euclid(DAY_MS) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The engine's handle. Cloning is not offered: one engine thread records.
pub struct Recorder {
    tx: SyncSender<Rec>,
    dropped: Arc<AtomicU64>,
}

impl Recorder {
    /// Salvages segments a crash left half-written, then starts the writer thread. Dropping the recorder
    /// finishes the open segments and ends the thread (join the handle to wait for that).
    pub fn start(dir: PathBuf) -> io::Result<(Recorder, std::thread::JoinHandle<()>)> {
        Self::with_capacity(dir, QUEUE)
    }

    pub fn with_capacity(
        dir: PathBuf,
        capacity: usize,
    ) -> io::Result<(Recorder, std::thread::JoinHandle<()>)> {
        fs::create_dir_all(&dir)?;
        // Fail now, not on every row, when the volume is not writable.
        let probe = dir.join(".probe");
        File::create(&probe)?;
        fs::remove_file(&probe)?;
        salvage_all(&dir);
        let (tx, rx) = mpsc::sync_channel::<Rec>(capacity);
        let handle = std::thread::Builder::new()
            .name("rmx-archive".into())
            .spawn(move || {
                let mut w = Writer::new(dir);
                let mut checked = Instant::now();
                loop {
                    match rx.recv_timeout(Duration::from_secs(5)) {
                        Ok(r) => w.write(&r),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => {
                            w.close_all();
                            return;
                        }
                    }
                    if checked.elapsed() >= Duration::from_secs(5) {
                        checked = Instant::now();
                        w.close_stale(crate::core::now_ms());
                    }
                }
            })?;
        Ok((
            Recorder {
                tx,
                dropped: Arc::default(),
            },
            handle,
        ))
    }

    /// Queues a row; never blocks. When the writer is behind (a stalled disk) the row is dropped and counted.
    pub fn record(&self, r: Rec) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(r) {
            let n = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
            if n == 1 || n.is_multiple_of(10_000) {
                eprintln!("rmx-server: archive writer is behind, {n} rows dropped so far");
            }
        }
    }

    /// Rows dropped since start (shown on `/health`).
    pub fn dropped(&self) -> Arc<AtomicU64> {
        self.dropped.clone()
    }
}

struct Open {
    hour: Ts,
    part: PathBuf,
    gz: GzEncoder<BufWriter<File>>,
}

struct Writer {
    dir: PathBuf,
    open: [Option<Open>; 2],
    /// After a failed open, rows of that dataset are skipped until this time (no log line per row).
    retry_at: [Instant; 2],
    line: String,
}

impl Writer {
    fn new(dir: PathBuf) -> Self {
        Writer {
            dir,
            open: [None, None],
            retry_at: [Instant::now(); 2],
            line: String::new(),
        }
    }

    fn write(&mut self, r: &Rec) {
        let d = r.dataset();
        let hour = r.ts().div_euclid(HOUR_MS);
        if self.open[d].as_ref().is_some_and(|o| o.hour != hour) {
            self.close(d);
        }
        if self.open[d].is_none() {
            if Instant::now() < self.retry_at[d] {
                return;
            }
            match open_segment(&self.dir, DATASETS[d], r.ts()) {
                Ok(o) => self.open[d] = Some(o),
                Err(e) => {
                    self.retry_at[d] = Instant::now() + Duration::from_secs(60);
                    eprintln!(
                        "rmx-server: archive: cannot open a {} segment: {e}",
                        DATASETS[d]
                    );
                    return;
                }
            }
        }
        self.line.clear();
        r.line(&mut self.line);
        let o = self.open[d].as_mut().expect("opened above");
        if let Err(e) = o.gz.write_all(self.line.as_bytes()) {
            eprintln!(
                "rmx-server: archive: write to {} failed: {e}",
                o.part.display()
            );
            self.close(d);
        }
    }

    /// Finishes the open segment; if that fails, keeps whatever whole rows reached the disk.
    fn close(&mut self, d: usize) {
        let Some(o) = self.open[d].take() else { return };
        let part = o.part.clone();
        if let Err(e) = finish(o) {
            eprintln!(
                "rmx-server: archive: finishing {} failed: {e}",
                part.display()
            );
            salvage(&part);
        }
    }

    fn close_stale(&mut self, now: Ts) {
        let current = (now - CLOSE_GRACE_MS).div_euclid(HOUR_MS);
        for d in 0..self.open.len() {
            if self.open[d].as_ref().is_some_and(|o| o.hour < current) {
                self.close(d);
            }
        }
    }

    fn close_all(&mut self) {
        for d in 0..self.open.len() {
            self.close(d);
        }
    }
}

fn open_segment(dir: &Path, dataset: &str, ts: Ts) -> io::Result<Open> {
    let day = dir.join(dataset).join(day_str(ts));
    fs::create_dir_all(&day)?;
    let hh = ts.rem_euclid(DAY_MS) / HOUR_MS;
    // The first row's ts makes the name unique; a clash (two segments starting the same millisecond) moves it on.
    for bump in 0..1000 {
        let part = day.join(format!("{hh:02}-{}.csv.gz.part", ts + bump));
        if part.with_extension("").exists() {
            continue;
        }
        match OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(f) => {
                return Ok(Open {
                    hour: ts.div_euclid(HOUR_MS),
                    part,
                    gz: GzEncoder::new(
                        BufWriter::with_capacity(64 * 1024, f),
                        Compression::default(),
                    ),
                })
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("no free segment name"))
}

/// Writes the gzip trailer, syncs and renames `x.csv.gz.part` to `x.csv.gz`.
fn finish(o: Open) -> io::Result<()> {
    let f = o.gz.finish()?.into_inner().map_err(|e| e.into_error())?;
    f.sync_all()?;
    fs::rename(&o.part, o.part.with_extension(""))
}

/// Recovers a `.part` a crash or a failed write left: its whole rows become a finished segment and the
/// `.part` goes, so the day is not held back for ever. A trailing partial row is dropped.
pub fn salvage(part: &Path) {
    let out = part.with_extension("");
    let r = (|| -> io::Result<u64> {
        let mut dec = MultiGzDecoder::new(File::open(part)?);
        let mut gz = GzEncoder::new(BufWriter::new(File::create(&out)?), Compression::default());
        let mut buf = vec![0u8; 64 * 1024];
        let mut carry: Vec<u8> = Vec::new();
        let mut kept = 0u64;
        loop {
            // A truncated stream ends in an error: everything decoded before it is still good.
            let n = match dec.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            carry.extend_from_slice(&buf[..n]);
            if let Some(i) = carry.iter().rposition(|b| *b == b'\n') {
                gz.write_all(&carry[..=i])?;
                kept += (i + 1) as u64;
                carry.drain(..=i);
            }
        }
        gz.finish()?
            .into_inner()
            .map_err(|e| e.into_error())?
            .sync_all()?;
        Ok(kept)
    })();
    match r {
        Ok(0) => {
            let _ = fs::remove_file(&out);
        }
        Ok(n) => eprintln!(
            "rmx-server: archive: salvaged {n} bytes of rows from {}",
            part.display()
        ),
        Err(e) => {
            eprintln!(
                "rmx-server: archive: salvage of {} failed, discarding it: {e}",
                part.display()
            );
            let _ = fs::remove_file(&out);
        }
    }
    let _ = fs::remove_file(part);
}

fn day_dirs(dir: &Path, dataset: &str) -> Vec<(String, PathBuf)> {
    let Ok(rd) = fs::read_dir(dir.join(dataset)) else {
        return vec![];
    };
    rd.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .collect()
}

fn salvage_all(dir: &Path) {
    for ds in DATASETS {
        for (_, day) in day_dirs(dir, ds) {
            for f in fs::read_dir(&day).into_iter().flatten().flatten() {
                if f.path().extension().is_some_and(|x| x == "part") {
                    salvage(&f.path());
                }
            }
        }
    }
}

/// Deletes the local segments of every `(dataset, day)` in `verified` (its R2 object was uploaded and
/// checked). Returns how many day directories went.
pub fn prune(dir: &Path, verified: &HashSet<(String, String)>) -> usize {
    let mut n = 0;
    for ds in DATASETS {
        for (day, path) in day_dirs(dir, ds) {
            if verified.contains(&(ds.to_string(), day)) {
                match fs::remove_dir_all(&path) {
                    Ok(()) => n += 1,
                    Err(e) => {
                        eprintln!("rmx-server: archive: cannot delete {}: {e}", path.display())
                    }
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use rmx_core::symbol_id;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rmx-archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn read_gz(p: &Path) -> String {
        let mut s = String::new();
        MultiGzDecoder::new(File::open(p).unwrap())
            .read_to_string(&mut s)
            .unwrap();
        s
    }

    fn segments(dir: &Path, ds: &str) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = day_dirs(dir, ds)
            .into_iter()
            .flat_map(|(_, d)| fs::read_dir(d).unwrap().flatten().map(|e| e.path()))
            .collect();
        v.sort();
        v
    }

    // 2026-12-04 13:00:00.250 UTC
    const T: Ts = 1_796_389_200_250;

    #[test]
    fn day_and_header() {
        assert_eq!(day_str(0), "1970-01-01");
        assert_eq!(day_str(T), "2026-12-04");
        assert_eq!(day_str(951_782_400_000), "2000-02-29");
        let h = depth_header();
        assert!(h.starts_with("ts,symbol,bid1,bid1_qty,bid2"));
        assert!(h.ends_with(",ask10,ask10_qty"));
        assert_eq!(h.split(',').count(), 2 + 4 * DEPTH_LEVELS);
    }

    #[test]
    fn row_formatting() {
        let pear = symbol_id("PEAR").unwrap();
        let rmhc = symbol_id("RMHC").unwrap();
        let mut s = String::new();
        Rec::Bbo {
            ts: T,
            symbol: pear,
            bid: Some((12_345, 10)),
            ask: None,
        }
        .line(&mut s);
        Rec::Bbo {
            ts: T,
            symbol: rmhc,
            bid: Some((100, 15_000)),
            ask: Some((101, 1)),
        }
        .line(&mut s);
        assert_eq!(
            s,
            format!("{T},PEAR,123.45,10,,\n{T},RMHC,1.00,1.5000,1.01,0.0001\n")
        );
        s.clear();
        Rec::Depth {
            ts: T,
            symbol: pear,
            bids: vec![(200, 1), (199, 2)],
            asks: vec![(201, 3)],
        }
        .line(&mut s);
        let f: Vec<&str> = s.trim_end().split(',').collect();
        assert_eq!(f.len(), depth_header().split(',').count());
        assert_eq!(
            &f[..6],
            &[T.to_string().as_str(), "PEAR", "2.00", "1", "1.99", "2"]
        );
        assert_eq!(
            &f[2 + 2 * DEPTH_LEVELS..2 + 2 * DEPTH_LEVELS + 4],
            &["2.01", "3", "", ""]
        );
    }

    #[test]
    fn rotates_hourly_and_by_day_and_finishes_on_drop() {
        let dir = tmp("rotate");
        let (rec, h) = Recorder::start(dir.clone()).unwrap();
        let pear = symbol_id("PEAR").unwrap();
        let bbo = |ts| Rec::Bbo {
            ts,
            symbol: pear,
            bid: Some((100, 1)),
            ask: Some((101, 1)),
        };
        rec.record(bbo(T));
        rec.record(bbo(T + 1));
        rec.record(bbo(T + HOUR_MS)); // next hour
        rec.record(bbo(T + 11 * HOUR_MS)); // 00:00 the next UTC day
        rec.record(Rec::Depth {
            ts: T,
            symbol: pear,
            bids: vec![],
            asks: vec![],
        });
        drop(rec);
        h.join().unwrap();
        let segs = segments(&dir, "bbo");
        let names: Vec<String> = segs
            .iter()
            .map(|p| {
                p.strip_prefix(dir.join("bbo"))
                    .unwrap()
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                format!("2026-12-04/13-{T}.csv.gz"),
                format!("2026-12-04/14-{}.csv.gz", T + HOUR_MS),
                format!("2026-12-05/00-{}.csv.gz", T + 11 * HOUR_MS),
            ]
        );
        assert_eq!(read_gz(&segs[0]).lines().count(), 2);
        // A day is its segments concatenated: gzip members back to back decode as one stream.
        let mut cat = Vec::new();
        for s in &segs[..2] {
            cat.extend(fs::read(s).unwrap());
        }
        let mut all = String::new();
        MultiGzDecoder::new(&cat[..])
            .read_to_string(&mut all)
            .unwrap();
        assert_eq!(all.lines().count(), 3);
        assert_eq!(segments(&dir, "depth").len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stale_hour_closes_without_new_rows() {
        let dir = tmp("stale");
        let mut w = Writer::new(dir.clone());
        let pear = symbol_id("PEAR").unwrap();
        w.write(&Rec::Bbo {
            ts: T,
            symbol: pear,
            bid: None,
            ask: None,
        });
        w.close_stale(T + 10_000);
        assert!(segments(&dir, "bbo")[0].extension().unwrap() == "part");
        w.close_stale(T + HOUR_MS + CLOSE_GRACE_MS);
        assert!(w.open[0].is_none());
        assert!(segments(&dir, "bbo")[0]
            .to_string_lossy()
            .ends_with(".csv.gz"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn salvages_a_truncated_segment() {
        let dir = tmp("salvage");
        let day = dir.join("bbo").join("2026-12-04");
        fs::create_dir_all(&day).unwrap();
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        for i in 0..5000 {
            writeln!(gz, "{i},PEAR,1.00,1,1.01,1").unwrap();
        }
        let full = gz.finish().unwrap();
        // Cut it mid-stream, as a crash would: no trailer, likely a partial last row.
        let part = day.join("13-1.csv.gz.part");
        fs::write(&part, &full[..full.len() * 2 / 3]).unwrap();
        let (rec, h) = Recorder::start(dir.clone()).unwrap();
        drop(rec);
        h.join().unwrap();
        assert!(!part.exists());
        let text = read_gz(&day.join("13-1.csv.gz"));
        let rows: Vec<&str> = text.lines().collect();
        assert!(rows.len() > 100 && rows.len() < 5000, "{} rows", rows.len());
        assert!(text.ends_with('\n'));
        for (i, r) in rows.iter().enumerate() {
            assert_eq!(*r, format!("{i},PEAR,1.00,1,1.01,1"));
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn full_queue_drops_instead_of_blocking() {
        let (tx, _rx) = mpsc::sync_channel(2);
        let rec = Recorder {
            tx,
            dropped: Arc::default(),
        };
        let pear = symbol_id("PEAR").unwrap();
        for i in 0..5 {
            rec.record(Rec::Bbo {
                ts: i,
                symbol: pear,
                bid: None,
                ask: None,
            });
        }
        assert_eq!(rec.dropped().load(Ordering::Relaxed), 3);
    }

    #[test]
    fn prune_deletes_only_verified_days() {
        let dir = tmp("prune");
        for (ds, day) in [
            ("bbo", "2026-12-01"),
            ("bbo", "2026-12-02"),
            ("depth", "2026-12-01"),
        ] {
            let d = dir.join(ds).join(day);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("00-1.csv.gz"), b"x").unwrap();
        }
        let verified: HashSet<(String, String)> = [
            ("bbo".to_string(), "2026-12-01".to_string()),
            ("trades".into(), "2026-12-02".into()),
        ]
        .into_iter()
        .collect();
        assert_eq!(prune(&dir, &verified), 1);
        assert!(!dir.join("bbo/2026-12-01").exists());
        assert!(dir.join("bbo/2026-12-02").exists());
        assert!(dir.join("depth/2026-12-01").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
