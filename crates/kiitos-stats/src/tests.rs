use super::*;

const DEBIAN: &str = include_str!("samples/debian.txt");
const UBUNTU: &str = include_str!("samples/ubuntu.txt");
const ALPINE: &str = include_str!("samples/alpine.txt");
const ROCKY: &str = include_str!("samples/rockylinux.txt");

/// A small reading with the given counters.
fn reading(uptime: f64, busy: u64, idle: u64, rx: u64, proc_jiffies: u64) -> String {
    format!(
        "@@time\n{uptime} 1\n@@stat\ncpu {busy} 0 0 {idle} 0 0 0 0 0 0\n\
         cpu0 {busy} 0 0 {idle} 0 0 0 0\n\
         @@net\nInter-| Receive\n face |bytes\n  lo: 9 0 0 0 0 0 0 0 9 0 0 0 0 0 0 0\n\
         eth0:{rx} 0 0 0 0 0 0 0 50 0 0 0 0 0 0 0\n\
         @@procs\n7 (my (odd) name) S 1 7 7 0 -1 0 0 0 0 0 {proc_jiffies} 0 0 0 20 0 1 0 500 9 10 0\n\
         @@kernel\n6.1\nx86_64\nsrv\n@@page\n4096\n@@users\n  PID USER\n    7 www-data\n@@end\n"
    )
}

#[test]
fn reads_real_distributions() {
    for (out, os) in [
        (DEBIAN, "Debian GNU/Linux 13 (trixie)"),
        (UBUNTU, "Ubuntu 24.04"),
        (ALPINE, "Alpine Linux v3.22"),
        (ROCKY, "Rocky Linux 9"),
    ] {
        let (s, _) = parse(out, None).unwrap();
        assert!(s.os.as_deref().unwrap().starts_with(os), "{:?}", s.os);
        assert_eq!(
            (s.hostname.as_str(), s.arch.as_str()),
            ("test-server", "x86_64")
        );
        assert!(s.uptime_secs > 0 && s.load.is_some(), "{os}");
        // The first reading already has percentages: it carries two samples.
        assert!((0.0..=100.0).contains(&s.cpu_percent.unwrap()), "{os}");
        assert!(!s.cores_percent.is_empty(), "{os}");
        let m = s.memory.unwrap();
        assert!(m.available > 0 && m.available < m.total && m.swap_used <= m.swap_total);
        // Only the root: no kernel mounts nor files mounted by the container.
        assert_eq!(s.disks.len(), 1, "{os}: {:?}", s.disks);
        assert_eq!(s.disks[0].mount, "/");
        assert!((73.0..75.0).contains(&s.disks[0].percent), "{os}");
        assert!(
            (5.0..8.0).contains(&s.disks[0].inodes_percent.unwrap()),
            "{os}"
        );
        assert_eq!(
            s.network
                .iter()
                .map(|n| n.name.as_str())
                .collect::<Vec<_>>(),
            ["eth0"]
        );
        assert!(!s.top_memory.is_empty(), "{os}");
    }
    assert_eq!(parse(DEBIAN, None).unwrap().0.reboot_required, Some(false));
    assert_eq!(parse(ROCKY, None).unwrap().0.reboot_required, None);
}

#[test]
fn compares_with_the_previous_reading() {
    let (first, sample) = parse(&reading(100.0, 1000, 1000, 5000, 10), None).unwrap();
    assert_eq!((first.cpu_percent, first.network.len()), (None, 0));
    let (s, _) = parse(&reading(105.0, 1100, 1300, 15_000, 60), Some(&sample)).unwrap();
    assert_eq!(s.cpu_percent, Some(25.0));
    assert_eq!(s.cores_percent, [25.0]);
    assert_eq!(
        s.network,
        [NetworkUse {
            name: "eth0".into(),
            rx: 2000.0,
            tx: 0.0
        }]
    );
    assert_eq!(s.top_cpu[0].name, "my (odd) name");
    assert_eq!(s.top_cpu[0].user.as_deref(), Some("www-data"));
    assert_eq!(
        (s.top_cpu[0].cpu_percent, s.top_cpu[0].memory),
        (12.5, 40_960)
    );
}

#[test]
fn a_restarted_server_does_not_give_absurd_values() {
    let (_, sample) = parse(&reading(9000.0, 90_000, 90_000, 9_000_000, 900), None).unwrap();
    let (s, _) = parse(&reading(20.0, 10, 90, 100, 5), Some(&sample)).unwrap();
    assert_eq!(
        (s.cpu_percent, s.network.len(), s.top_cpu.len()),
        (None, 0, 0)
    );
}

#[test]
fn disks_with_numbers_spaces_and_repeated_mounts() {
    let out = reading(1.0, 1, 1, 1, 1).replace(
        "@@end",
        "@@mounts\n/dev/sda1 / ext4 rw 0 0\n/dev/sda1 /srv/bind ext4 rw 0 0\n//nas/My\\040Files /mnt/My\\040Files cifs rw 0 0\n/dev/sdb1 /data btrfs rw 0 0\ntmpfs /run tmpfs rw 0 0\noverlay /var/lib/docker/overlay2/x/merged overlay rw 0 0\n\
         @@df\nFilesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda1 1 1 0 100% /\n/dev/sda1 1 1 0 100% /srv/bind\n//nas/My Files 200 50 150 25% /mnt/My Files\n/dev/sdb1 1000 800 100 89% /data\ntmpfs 5 1 4 20% /run\noverlay 1 1 0 100% /var/lib/docker/overlay2/x/merged\n\
         @@dfi\nFilesystem Inodes IUsed IFree IUse% Mounted on\n/dev/sda1 100 95 5 95% /\n/dev/sdb1 0 0 0 - /data\n@@end",
    );
    let (s, _) = parse(&out, None).unwrap();
    let seen: Vec<_> = s
        .disks
        .iter()
        .map(|d| {
            (
                d.device.as_str(),
                d.mount.as_str(),
                d.total,
                d.percent.round(),
                d.inodes_percent,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("/dev/sda1", "/", 1024, 100.0, Some(95.0)),
            ("/dev/sdb1", "/data", 1_024_000, 89.0, None),
            ("//nas/My Files", "/mnt/My Files", 204_800, 25.0, None),
        ]
    );
}

#[test]
fn full_disks_and_volumes_of_a_container() {
    let out = reading(1.0, 1, 1, 1, 1).replace(
        "@@end",
        "@@mounts\noverlay / overlay rw 0 0\n/dev/sda1 /etc/hosts ext4 rw 0 0\n/dev/sdb1 /data ext4 rw 0 0\n\
         @@df\nFilesystem 1024-blocks Used Available Capacity Mounted on\noverlay 1000 500 500 50% /\n/dev/sda1 1000 500 500 50% /etc/hosts\n/dev/sdb1 1000 990 -40 104% /data\n@@end",
    );
    let (s, _) = parse(&out, None).unwrap();
    let seen: Vec<_> = s
        .disks
        .iter()
        .map(|d| (d.mount.as_str(), d.percent))
        .collect();
    // A volume as big as the root is another disk; less than nothing is full.
    assert_eq!(seen, [("/", 50.0), ("/data", 100.0)]);
}

#[test]
fn memory_with_other_page_sizes() {
    let memory = |page: &str| {
        let out = reading(1.0, 1, 1, 1, 1).replace("@@page\n4096", &format!("@@page\n{page}"));
        parse(&out, None).unwrap().0.top_memory[0].memory
    };
    assert_eq!(memory("65536"), 655_360);
    assert_eq!(memory("KernelPageSize:       64 kB"), 655_360);
}

#[test]
fn an_idle_server_still_lists_processes() {
    let (first, sample) = parse(&reading(100.0, 1000, 1000, 1, 10), None).unwrap();
    assert!(first.top_cpu.is_empty());
    let (s, _) = parse(&reading(105.0, 1000, 1500, 1, 10), Some(&sample)).unwrap();
    assert_eq!((s.top_cpu.len(), s.top_cpu[0].cpu_percent), (1, 0.0));
}

#[test]
fn missing_data_does_not_fail_the_rest() {
    let (s, _) = parse(&reading(1.0, 1, 1, 1, 1), None).unwrap();
    assert!(s.os.is_none() && s.load.is_none() && s.memory.is_none() && s.disks.is_empty());
    assert_eq!(s.kernel, "6.1");
}

#[test]
fn other_systems_and_cut_output() {
    assert_eq!(
        parse("@@unsupported\nDarwin\n", None).unwrap_err(),
        StatsError::Unsupported("Darwin".into())
    );
    let cut = reading(1.0, 1, 1, 1, 1).replace("@@end\n", "");
    assert_eq!(parse(&cut, None).unwrap_err(), StatsError::Invalid);
    assert_eq!(parse("", None).unwrap_err(), StatsError::Invalid);
}

/// The real command on the machine that runs the tests.
#[cfg(target_os = "linux")]
#[test]
fn the_command_works_here() {
    let run = |first| {
        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(command(first))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let (s, sample) = parse(&run(true), None).unwrap();
    assert!(s.cpu_percent.is_some() && s.memory.is_some() && !s.top_memory.is_empty());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let (s, _) = parse(&run(false), Some(&sample)).unwrap();
    assert!(s.cpu_percent.is_some());
}
