LC_ALL=C; export LC_ALL
s() { echo "@@$1"; }
[ "$(uname -s 2>/dev/null)" = Linux ] && [ -r /proc/stat ] || { s unsupported; uname -s; exit 0; }
T=; command -v timeout >/dev/null 2>&1 && timeout 5 true >/dev/null 2>&1 && T="timeout 5"
c() { s "$1"; cat /proc/uptime; s "stat$2"; grep ^cpu /proc/stat; s "net$2"; cat /proc/net/dev; s "procs$2"; cat /proc/[0-9]*/stat 2>/dev/null; }
if [ "$FIRST" = 1 ]; then c time0 0; sleep 1; fi
c time ""
s kernel; uname -r; uname -m; uname -n
s os; cat /etc/os-release 2>/dev/null
s load; cat /proc/loadavg
s mem; cat /proc/meminfo
s page; getconf PAGESIZE 2>/dev/null || grep -m 1 ^KernelPageSize /proc/self/smaps 2>/dev/null
s reboot; if [ -e /var/run/reboot-required ]; then echo yes; elif [ -e /etc/debian_version ]; then echo no; fi
s mounts; cat /proc/mounts
s df; $T df -kP 2>/dev/null
s dfi; $T df -iP 2>/dev/null
s users; ps -eo pid,user 2>/dev/null || ps -o pid,user 2>/dev/null
s end
