# Testing

This repo is qualified by a Rust contract model plus an Atto fixture, per
the mandatory language policy in README.md: Rust and Atto are the only
implementation and testing languages, negative cases are required, skipped
cases never count as passing, and runs record exact revisions and outcomes.

## How to run

```bash
cargo test --all-targets
```

The CI contract workflow (`.github/workflows/contract.yml`) runs the same
command on every push and pull request.

## Rust contract model — `tests/model.rs`

A std-only model of the gossip contract: membership convergence, partition
isolation, bounded convergence rounds and duplicate absorption. Each rule
carries a positive and a negative case:

- `membership_converges_without_partition` — all nodes agree given
  enough rounds.
- `a_partition_isolates_updates` — no updates cross the partition.
- `convergence_rounds_are_bounded` — a known budget suffices for a known
  size.
- `duplicate_announcements_are_absorbed` — re-gossip changes nothing.

Seeded tests use a deterministic LCG so a failure is replayable from the
same seed.

## Atto fixture — `atto/gossip.atto`

The same rules expressed in Atto. Marked NOT_EXECUTED: the Atto backend
for this repo is not yet verified, so the fixture is a written contract,
not a passing test, until a backend runs it. Outcomes will be recorded
here with the exact revision.

## Qualification areas

Derived from the README mission: membership convergence under partitions
and bounded liveness. Covered today by the convergence and isolation
cases; failure detection timing (phi-accrual style) is tracked as an issue
in this repo.