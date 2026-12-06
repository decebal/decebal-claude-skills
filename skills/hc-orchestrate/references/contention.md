# Shared resources

Children are separate sessions on one machine. They contend for CPU, disk,
ports, package-manager caches and the owner's attention.

## Build lock

One compile at a time on the machine. Two concurrent builds are slower in wall
clock than the same two in sequence, and both miss the gate's time cap.

```sh
cos lock run -- cargo test -p <crate>          # default lock "build"
cos lock run --lock dev-app -- <dev server cmd> # a named lock for a port or app
```

- Waiters are served in arrival order; `cos lock status` shows the holder and
  the queue.
- A holder whose PID is gone is reclaimed.
- The command runs under the same 300 s ceiling as every gate, killed then
  reaped. A compile that needs more is split, not given more time.
- Before diagnosing a slow gate, count compilers: `pgrep -x rustc | wc -l`. A
  build outside the lock (another project) still competes for CPU.

## Disk

Put each child's build directory on the drive with room, one per worktree, and
seed it as a copy-on-write clone. When free space drops, the parent broadcasts
`DISK STOP` to the group; children start no build and delete only their own
rebuildable output. `DISK OK` resumes. A child never deletes another child's
build directory on a `du` number: clones share blocks.

## Ports and single-instance apps

A dev server or desktop app that binds a fixed port is a lock, not a race. Run it
through a named lock; never let one lane kill another's process on that port.

## Load

At a high load average, the parent hands out `GATES GO <head>` one lane at a
time instead of letting every lane gate at once.

## The owner's attention

The owner answers prompts in several terminals. Name which terminal is waiting
on them in every report. A question asked in the parent's own dialog while
children report will be answered by the next incoming message, not the owner.
