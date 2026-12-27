# plato-relay

Fewest-hop routing over a directed, trust-weighted graph held in one
in-memory table: among shortest paths, the one whose trust values have
the largest product; delivery charges the sender energy and slightly
raises trust along the path used.

## Why it exists

When agents can only reach each other through intermediaries they trust
to varying degrees, which route should a message take? This crate is
the smallest form of that decision: agents (`u32` ids) with energy,
directed trust links in `[0, 1]`, and a router that optimises
lexicographically — hops first, trust second — plus the bookkeeping
(energy cost, trust boost on use, half-life decay) around one delivery.

Negative space. It opens **no network connections**: "send" means
"find a path and update the table", not transmit bytes. There is no
queueing, backpressure, retry, ordering, authentication, or payload
handling (`Message::payload` is carried and ignored; `nutrient` and
`hop_count` fields are unused by `send`). Trust is a caller-asserted
number, not evidence: nothing here measures whether an agent actually
forwarded anything. For general graph algorithms use `petgraph`; for
real transport use your network stack and treat this as a route
*chooser* whose output path you then act on.

Prior art, checked 2026-12-27 on crates.io: `petgraph` provides BFS/
Dijkstra over general graphs. The lexicographic objective below can be
encoded as Dijkstra with lexicographic weights; this crate exists to
bundle that objective with the energy/trust bookkeeping, not because
the routing mathematics is new. The mycorrhizal-network framing is a
metaphor for trust links; no biological claim is made.

## Theory

### Graph model

Vertices are agents added with `add_agent(id, energy)` (re-adding an id
replaces the agent, resetting energy and `alive = true`). A directed
edge `a → b` exists iff `set_trust(a, b, t)` was called with the stored
value `t ∈ (0, 1]` after clamping; `t = 0` stores an edge that routing
ignores. Trust may be set for agents that do not exist; such edges
count in statistics but cannot be routed through until both endpoints
exist and the *target* is alive. Edge direction matters: `a → b` says
nothing about `b → a`.

### Routing objective and algorithm

`find_path(from, to, max_hops)` returns a path minimising, in order:

1. number of hops (edges), subject to `hops ≤ max_hops`;
2. among those, maximising `Π trust(edge)` over the path's edges.

Equivalently it maximises `Σ ln trust(edge)` among shortest paths;
logarithms keep long products from underflowing. Implementation is
layered BFS: layer `k` holds every vertex first reached in `k` hops
with the best log-trust score to it, and a vertex once seen is never
revisited at a greater hop count. Correctness sketch: BFS layers give
fewest hops by the standard argument; within a layer, keeping only the
best score per vertex is safe because any continuation appends the same
edges to either prefix, preserving the order of total scores (optimal
substructure); vertices in earlier layers cannot be part of a shortest
path to a later-layer target. Ties in score are broken by smallest
parent id (layers are `BTreeMap`s, first writer wins), so results are
deterministic for a given table. Cost O(V + E) time, O(V + E) memory
(the adjacency list is rebuilt per call).

Consequences worth knowing before use:

- **A weak direct edge beats a strong detour.** With `0→2` trust `0.3`
  and `0→1→2` trusts `0.8, 0.6` (product `0.48`), the path is `[0, 2]`.
  If you want trust to dominate hops, this is the wrong objective.
- `from == to` yields `[from]` (0 hops) if the agent exists, even with
  `max_hops = 0`, and even if the agent is not alive (see below).
- Missing source or destination → `None`. A dead *intermediate or
  destination* (other than the `from == to` case) cannot be routed to;
  a dead *source* still routes — `alive` is checked on edge targets
  only. There is no public way to set `alive = false` except mutating
  the `Agent` obtained… there is none: `agent()` returns `&Agent`, so
  in practice every added agent is alive until `remove_agent`. The
  flag is vestigial in 0.3.1 and is documented as such.
- `spore_probe(source, max_hops)` is `find_path` to every other agent,
  sorted: O(V·(V + E)). It discovers reachability, nothing more.

### Delivery bookkeeping

`send(msg)` (default `max_hops = 4` from `Message::new`) either refuses
with `delivered = false`, empty path, zero cost, and a `reason` string,
or delivers and mutates the table:

- Cost: `cost = max(hops·hop_cost − hops·nutrient_per_hop, 0)`, charged
  to the **sender only**; intermediates pay nothing. Defaults:
  `hop_cost = 0.1`, `nutrient_per_hop = 0.02`, so a 1-hop delivery
  costs `0.08`. "Nutrient" is a discount, not a credit to anyone.
- Refusals, in check order: source missing; destination missing;
  `hop_cost`/`nutrient_per_hop` negative or non-finite (config is only
  validated here, at send time); no path within `max_hops`;
  sender energy `< cost` or NaN. A refused send changes nothing.
- On delivery, each traversed edge's trust increases by `trust_boost`
  (default `0.01`, clamped to 1). `degrade_trust` subtracts
  `trust_degrade` (default `0.02`, clamped to 0) but is never called
  by `send` — degradation is the caller's policy.
- `with_config(...)` sets all five parameters with no validation:
  negative/NaN boost or degrade values are stored and then act through
  `set_trust`'s clamping (NaN boost leaves trust unchanged because
  `set_trust` refuses NaN; negative boost lowers trust on delivery).

### Trust decay

`decay_all_trust(elapsed_secs)` multiplies every stored trust by
`0.5^(elapsed / halflife)` (default halflife 3600 s; a configured
halflife of 0 is treated as 1 s). This is true exponential decay:
after one halflife every trust halves, including intervals shorter
than the halflife. Zero elapsed is a no-op. Decay applies to stored
zero edges too (they stay zero) and to edges of nonexistent agents.

### Statistics

`connection_count()` counts edges with trust `> 0`.
`average_trust()` divides by **all stored edges including zero-trust
ones** — set an edge to 0 and the average falls; `remove_agent` is the
way to delete edges. `strongest_connection`/`weakest_connection`
consider only `> 0` edges, ties broken by smallest `(from, to)` pair,
and return `None` when no positive edge exists.

## Worked example

```rust
use plato_relay::{Message, RelayNetwork};

let mut net = RelayNetwork::new();
for id in [0, 1, 2] { net.add_agent(id, 10.0); }
net.set_trust(0, 1, 0.8);
net.set_trust(1, 2, 0.6);
net.set_trust(0, 2, 0.3);

// Fewest hops wins over trust product: direct 0.3 beats 0.8*0.6 = 0.48.
assert_eq!(net.find_path(0, 2, 4), Some(vec![0, 2]));

let result = net.send(Message::new(0, 2, "hello"));
assert!(result.delivered);
assert_eq!(result.hops, 1);
assert!((result.cost - 0.08).abs() < 1e-6); // 0.1 hop cost - 0.02 nutrient
assert!((net.agent(0).unwrap().energy - 9.92).abs() < 1e-6);
assert!((net.trust(0, 2) - 0.31).abs() < 1e-6); // boosted by use

net.decay_all_trust(3600); // one default halflife
assert!((net.trust(0, 2) - 0.155).abs() < 1e-6);
```

Measured (2026-12-27, ProArt WSL x86_64, single run): 33 unit/repair
tests plus doctests pass in under a second. Routing is O(V + E) per
call with the adjacency rebuilt each time; no throughput number is
claimed for large graphs — benchmark `find_path` on your graph shape
before relying on it at scale.

## API guide

Install:

```toml
[dependencies]
plato-relay = "0.3.1"
```

Zero dependencies. Types: `AgentId = u32`, `Message`, `DeliveryResult`,
`Agent`, `RelayNetwork` (all fields of the first three are public).

| Signature | Failure mode |
|---|---|
| `RelayNetwork::new() / with_config(hop_cost, nutrient, boost, degrade, halflife_secs)` | unvalidated config; checked at `send` |
| `add_agent(&mut self, id: AgentId, energy: f32)` | replaces existing id |
| `remove_agent(&mut self, id: AgentId)` | also deletes its trust edges; absent id is a no-op |
| `set_trust(&mut self, from, to, level: f32) -> bool` | NaN → `false`, unchanged; else clamp `[0,1]`, `true` |
| `trust(&self, from, to) -> f32` | 0.0 if unset |
| `boost_trust / degrade_trust(&mut self, from, to)` | creates the edge if absent (from 0.0) |
| `decay_all_trust(&mut self, elapsed_secs: u64)` | 0 = no-op |
| `find_path(&self, from, to, max_hops: u32) -> Option<Vec<AgentId>>` | `None`: missing endpoint or no path in budget |
| `send(&mut self, msg: Message) -> DeliveryResult` | refusal reasons enumerated in Theory |
| `spore_probe(&self, source, max_hops) -> Vec<AgentId>` | empty if source missing |
| `agent / agent_count / alive_agents` | `alive_agents` sorted ascending |
| `connection_count / average_trust / strongest_connection / weakest_connection` | see Statistics |

Nothing panics on caller input. There is no error enum; failure is
`bool`/`Option`/`DeliveryResult.reason` as tabulated. All arithmetic
is `f32` except path scores (`f64` log-trust).

## Honest limitations

- No transport, queueing, or delivery guarantee of any kind; payload,
  `nutrient`, and `hop_count` on `Message` are ignored by `send`.
- Lexicographic objective only: no weighted-sum or trust-first mode,
  no per-edge cost other than hop count.
- `alive` cannot be set false through the public API; dead-source
  routing is therefore unreachable in practice but present in code.
- Energy is charged to the sender only and never replenished by the
  crate; trust boost on delivery is unconditional (a delivered message
  raises trust even if its content was garbage).
- Adjacency rebuilt per `find_path`; `spore_probe` is O(V·(V+E)).
- Config validated only at `send`, and only two of five parameters.

## Not this? Look next

- Need general graph algorithms or weighted shortest paths? Use
  `petgraph` — this objective is fixed and lexicographic.
- Need an actual message transport? Use your network/IPC stack; feed
  it the path this crate returns.
- Need a belief scalar with evidence updates? Use `flux-confidence`.
- Need knowledge tiles and dependency shape? Use `plato-room`.

## Goes with

Recipe: maintain agents/trust here → `find_path` or `send` to choose a
route → hand the `Vec<AgentId>` path to your transport → call
`decay_all_trust(elapsed)` on a timer and `degrade_trust` on observed
failures. Handoff types: `Vec<AgentId>` (`u32`s), `f32` trust/energy.
Upstream, trust values can come from `flux-confidence` values cast to
`f32`; downstream, a `plato-room` tile can record a delivery as a
`Fact`/`Failure` tile. Those integrations are the caller's code; this
crate depends on neither.

## Help improve / expand

- Make `alive` settable (`set_alive(id, bool)`) and check source
  aliveness in `find_path`; done = tests for dead source/intermediate/
  destination and `from == to` dead case decided explicitly.
- Cache adjacency with invalidation on trust/agent mutation; done =
  existing tests green plus a benchmark note with graph size and time.
- Add a trust-first routing mode (`find_path_trust_first`) via Dijkstra
  on `-ln trust`; done = test where it disagrees with `find_path` on
  the Worked-example graph.

## Interconnections

PLATO family: trust scalars pair with `flux-confidence`; delivery
records pair with `plato-room` tiles. Family map:
`INTERCONNECTIONS.md` in the `synergy-brainstorming` repository.

## References

- Dijkstra, E. W. (1959). "A note on two problems in connexion with
  graphs." *Numerische Mathematik* 1, 269–271.
- Cormen, T. H. et al. (2022). *Introduction to Algorithms*, 4th ed.,
  MIT Press. (BFS layers and optimal substructure, Ch. 20/22.)

## License

MIT
