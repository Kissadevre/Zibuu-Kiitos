//! Overview of a Linux server from one read-only shell command: no sudo and
//! nothing to install. The data come from `/proc`, `df` and `ps`, with GNU
//! tools or BusyBox; what a server does not offer is `None` or empty.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

/// Processes kept of each order (CPU and memory).
const TOP: usize = 10;

/// Command for `sh -c`. The first reading takes two samples one second
/// apart; the next ones are compared with the previous [`Sample`].
pub fn command(first: bool) -> String {
    format!(
        "FIRST={}\n{}",
        u8::from(first),
        include_str!("read.sh").trim_end()
    )
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ServerStats {
    pub hostname: String,
    /// e.g. `Debian GNU/Linux 13 (trixie)`
    pub os: Option<String>,
    pub kernel: String,
    pub arch: String,
    #[ts(type = "number")]
    pub uptime_secs: u64,
    /// `None` when the distribution does not say.
    pub reboot_required: Option<bool>,
    /// 0–100, all cores together.
    pub cpu_percent: Option<f64>,
    pub cores_percent: Vec<f64>,
    pub load: Option<[f64; 3]>,
    pub memory: Option<MemoryUse>,
    pub disks: Vec<DiskUse>,
    pub network: Vec<NetworkUse>,
    pub top_cpu: Vec<ProcessUse>,
    pub top_memory: Vec<ProcessUse>,
}

/// Bytes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MemoryUse {
    #[ts(type = "number")]
    pub total: u64,
    #[ts(type = "number")]
    pub available: u64,
    #[ts(type = "number")]
    pub swap_total: u64,
    #[ts(type = "number")]
    pub swap_used: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DiskUse {
    pub mount: String,
    pub device: String,
    pub fs: String,
    /// Bytes.
    #[ts(type = "number")]
    pub total: u64,
    #[ts(type = "number")]
    pub used: u64,
    /// 0–100 of what users can fill, like `df`.
    pub percent: f64,
    /// `None` where inodes have no fixed limit (btrfs, vfat…).
    pub inodes_percent: Option<f64>,
}

/// Bytes per second.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NetworkUse {
    pub name: String,
    pub rx: f64,
    pub tx: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ProcessUse {
    pub pid: u32,
    pub name: String,
    pub user: Option<String>,
    /// 100 is one whole core, like `top`.
    pub cpu_percent: f64,
    /// Resident memory in bytes.
    #[ts(type = "number")]
    pub memory: u64,
}

/// Counters of one reading, to compare with the next one.
#[derive(Debug, Clone, Default)]
pub struct Sample {
    uptime: f64,
    /// `cpu`, `cpu0`… → (busy, total)
    cpu: Vec<(String, u64, u64)>,
    net: HashMap<String, (u64, u64)>,
    /// (pid, start time) → jiffies: a reused pid is another process.
    procs: HashMap<(u32, u64), u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatsError {
    /// Not Linux; carries what `uname -s` said.
    Unsupported(String),
    /// The output is not the one of the command, or was cut.
    Invalid,
}

fn sections(out: &str) -> HashMap<&str, Vec<&str>> {
    let mut map: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut current = None;
    for line in out.lines() {
        if let Some(name) = line.strip_prefix("@@") {
            map.entry(name).or_default();
            current = Some(name);
        } else if let Some(name) = current {
            map.entry(name).or_default().push(line);
        }
    }
    map
}

struct Proc<'a> {
    pid: u32,
    name: &'a str,
    start: u64,
    jiffies: u64,
    pages: u64,
}

/// A line of `/proc/<pid>/stat`; the name may have spaces and parentheses.
fn process(line: &str) -> Option<Proc<'_>> {
    let (pid, rest) = line.split_once(" (")?;
    let (name, rest) = rest.rsplit_once(") ")?;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let n = |i: usize| f.get(i)?.parse::<u64>().ok();
    Some(Proc {
        pid: pid.parse().ok()?,
        name,
        jiffies: n(11)? + n(12)?,
        start: n(19)?,
        pages: n(21)?,
    })
}

fn sample(s: &HashMap<&str, Vec<&str>>, suffix: &str) -> Option<Sample> {
    let get = |name: &str| s.get(format!("{name}{suffix}").as_str());
    let uptime = get("time")?
        .first()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let cpu = get("stat")?
        .iter()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let name = f.next()?.to_string();
            // user nice system idle iowait irq softirq steal; guest time is
            // already part of user.
            let v: Vec<u64> = f.take(8).filter_map(|x| x.parse().ok()).collect();
            let total: u64 = v.iter().sum();
            let idle = v.get(3)? + v.get(4).unwrap_or(&0);
            Some((name, total - idle, total))
        })
        .collect();
    let net = get("net")?
        .iter()
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let v: Vec<&str> = rest.split_whitespace().collect();
            Some((
                name.trim().to_string(),
                (v.first()?.parse().ok()?, v.get(8)?.parse().ok()?),
            ))
        })
        .collect();
    let procs = get("procs")?
        .iter()
        .filter_map(|l| process(l))
        .map(|p| ((p.pid, p.start), p.jiffies))
        .collect();
    Some(Sample {
        uptime,
        cpu,
        net,
        procs,
    })
}

/// Of a real disk, not a view of the kernel or of another one.
fn real_disk(device: &str, fs: &str, mount: &str) -> bool {
    const VIRTUAL: &[&str] = &[
        "tmpfs", "devtmpfs", "ramfs", "squashfs", "efivarfs", "iso9660", "overlay", "nsfs",
    ];
    // Files that Docker mounts in a container from the disk behind its root.
    const CONTAINER: &[&str] = &["/etc/hosts", "/etc/hostname", "/etc/resolv.conf"];
    if CONTAINER.contains(&mount) {
        return false;
    }
    mount == "/" || (!VIRTUAL.contains(&fs) && (device.contains('/') || fs == "zfs"))
}

/// `/proc/mounts` writes spaces and other characters as `\040`.
fn unescape(s: &str) -> String {
    ["\\040", "\\011", "\\012"]
        .iter()
        .zip([" ", "\t", "\n"])
        .fold(s.to_string(), |s, (a, b)| s.replace(a, b))
        .replace("\\134", "\\")
}

/// Rows of `df -P`: (device, [total, used, available], mount). A full disk may
/// say that a negative space is available, once the reserved one is in use.
fn df<'a>(lines: &'a [&'a str]) -> impl Iterator<Item = (&'a str, [Option<u64>; 3], &'a str)> {
    lines.iter().skip(1).filter_map(|l| {
        // The mount point is what follows the percentage; it may have spaces.
        // A device may have them too, so the numbers are found from there.
        let slash = l.match_indices(" /").map(|(i, _)| i).find(|&i| {
            let head = l[..i].trim_end();
            head.ends_with('%') || head.ends_with(" -")
        })?;
        let mount = &l[slash + 1..];
        let field = |s: &'a str| {
            let s = s.trim_end();
            s.rsplit_once(char::is_whitespace)
        };
        let (rest, _percent) = field(&l[..slash])?;
        let (rest, available) = field(rest)?;
        let (rest, used) = field(rest)?;
        let (device, total) = field(rest)?;
        Some((
            device.trim_end(),
            [total, used, available]
                .map(|x| x.parse::<i64>().ok().map(|n| n.max(0).unsigned_abs())),
            mount,
        ))
    })
}

/// `4096` of `getconf`, or `KernelPageSize:   4 kB` where it is missing.
fn page_size(line: &str) -> Option<u64> {
    match line.strip_prefix("KernelPageSize:") {
        Some(kb) => Some(kb.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()? * 1024),
        None => line.trim().parse().ok(),
    }
}

fn ratio(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64 * 100.0).clamp(0.0, 100.0)
    }
}

/// Reads the output of [`command`]. `previous` is the sample of an earlier
/// reading of the same server; without it, the output has its own.
pub fn parse(out: &str, previous: Option<&Sample>) -> Result<(ServerStats, Sample), StatsError> {
    let s = sections(out);
    if let Some(u) = s.get("unsupported") {
        return Err(StatsError::Unsupported(
            u.first().unwrap_or(&"").trim().to_string(),
        ));
    }
    if !s.contains_key("end") {
        return Err(StatsError::Invalid);
    }
    let now = sample(&s, "").ok_or(StatsError::Invalid)?;
    let own = sample(&s, "0");
    // A restart sets the counters to zero: such a sample is of no use.
    let before = own.as_ref().or(previous).filter(|b| b.uptime < now.uptime);
    let lines = |name: &str| s.get(name).map(Vec::as_slice).unwrap_or_default();
    let text = |name: &str, i: usize| lines(name).get(i).unwrap_or(&"").trim().to_string();

    let mut stats = ServerStats {
        kernel: text("kernel", 0),
        arch: text("kernel", 1),
        hostname: text("kernel", 2),
        uptime_secs: now.uptime as u64,
        reboot_required: match text("reboot", 0).as_str() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        },
        ..Default::default()
    };
    let release = |key: &str| {
        lines("os")
            .iter()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim_matches(['"', '\'']).to_string())
            .filter(|v| !v.is_empty())
    };
    stats.os = release("PRETTY_NAME").or_else(|| release("NAME"));
    let load: Vec<f64> = text("load", 0)
        .split_whitespace()
        .take(3)
        .filter_map(|x| x.parse().ok())
        .collect();
    stats.load = load.try_into().ok();

    let mem: HashMap<&str, u64> = lines("mem")
        .iter()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k, v.split_whitespace().next()?.parse::<u64>().ok()? * 1024))
        })
        .collect();
    let m = |k: &str| mem.get(k).copied();
    stats.memory = m("MemTotal").map(|total| MemoryUse {
        total,
        // Kernels before 3.14 do not estimate it.
        available: m("MemAvailable")
            .unwrap_or_else(|| {
                ["MemFree", "Buffers", "Cached"]
                    .iter()
                    .filter_map(|k| m(k))
                    .sum()
            })
            .min(total),
        swap_total: m("SwapTotal").unwrap_or(0),
        swap_used: m("SwapTotal")
            .unwrap_or(0)
            .saturating_sub(m("SwapFree").unwrap_or(0)),
    });

    let mut cpu_total = 0;
    if let Some(b) = before {
        for (name, busy, total) in &now.cpu {
            let Some((_, busy0, total0)) = b.cpu.iter().find(|(n, ..)| n == name) else {
                continue;
            };
            let spent = total.saturating_sub(*total0);
            let percent = ratio(busy.saturating_sub(*busy0), spent);
            if name == "cpu" {
                cpu_total = spent;
                stats.cpu_percent = Some(percent);
            } else {
                stats.cores_percent.push(percent);
            }
        }
        let secs = now.uptime - b.uptime;
        stats.network = now
            .net
            .iter()
            .filter(|(n, _)| *n != "lo" && !n.starts_with("veth"))
            .filter_map(|(n, (rx, tx))| {
                let (rx0, tx0) = b.net.get(n)?;
                Some(NetworkUse {
                    name: n.clone(),
                    rx: rx.saturating_sub(*rx0) as f64 / secs,
                    tx: tx.saturating_sub(*tx0) as f64 / secs,
                })
            })
            .collect();
        stats.network.sort_by(|a, b| a.name.cmp(&b.name));
    }

    let mounts: HashMap<String, (&str, &str)> = lines("mounts")
        .iter()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (device, mount, fs) = (f.next()?, f.next()?, f.next()?);
            Some((unescape(mount), (device, fs)))
        })
        .collect();
    let inodes: HashMap<&str, f64> = df(lines("dfi"))
        .filter_map(|(_, n, mount)| match n {
            [Some(total), Some(used), _] if total > 0 => Some((mount, ratio(used, total))),
            _ => None,
        })
        .collect();
    for (device, n, mount) in df(lines("df")) {
        let [Some(total), Some(used), Some(available)] = n else {
            continue;
        };
        let fs = mounts.get(mount).map_or("", |(_, fs)| fs);
        if total == 0 || !real_disk(device, fs, mount) {
            continue;
        }
        let disk = DiskUse {
            mount: mount.to_string(),
            device: device.to_string(),
            fs: fs.to_string(),
            total: total * 1024,
            used: used * 1024,
            percent: ratio(used, used + available),
            inodes_percent: inodes.get(mount).copied(),
        };
        // The same disk mounted in several places counts once.
        match stats
            .disks
            .iter_mut()
            .find(|d| d.total == disk.total && d.device == disk.device)
        {
            Some(d) if disk.mount.len() < d.mount.len() => *d = disk,
            Some(_) => {}
            None => stats.disks.push(disk),
        }
    }
    stats.disks.sort_by(|a, b| a.mount.cmp(&b.mount));

    let users: HashMap<u32, &str> = lines("users")
        .iter()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            Some((f.next()?.parse().ok()?, f.next()?))
        })
        .collect();
    let page = page_size(&text("page", 0)).unwrap_or(4096);
    let cores = now.cpu.iter().filter(|(n, ..)| n != "cpu").count().max(1);
    let mut procs: Vec<ProcessUse> = lines("procs")
        .iter()
        .filter_map(|l| process(l))
        .map(|p| {
            // One that started after the earlier sample used all its time since.
            let spent = before.map_or(0, |b| {
                p.jiffies
                    .saturating_sub(b.procs.get(&(p.pid, p.start)).copied().unwrap_or(0))
            });
            ProcessUse {
                pid: p.pid,
                name: p.name.to_string(),
                user: users.get(&p.pid).map(ToString::to_string),
                cpu_percent: ratio(spent, cpu_total) * cores as f64,
                memory: p.pages * page,
            }
        })
        .collect();
    procs.sort_by_key(|p| std::cmp::Reverse(p.memory));
    stats.top_memory = procs
        .iter()
        .filter(|p| p.memory > 0)
        .take(TOP)
        .cloned()
        .collect();
    procs.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent));
    // On an idle server they are all at 0: the ones with most memory stay first.
    if cpu_total > 0 {
        stats.top_cpu = procs
            .into_iter()
            .filter(|p| p.cpu_percent > 0.0 || p.memory > 0)
            .take(TOP)
            .collect();
    }
    Ok((stats, now))
}

#[cfg(test)]
mod tests;
