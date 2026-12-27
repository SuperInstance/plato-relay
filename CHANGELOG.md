# Changelog

## 0.3.1

- Textbook README: lexicographic routing objective with proof sketch, delivery bookkeeping, vestigial `alive` flag stated, near-miss routing. No API or behaviour change; invariant tests added.

## 0.3.0

- `find_path` honours `max_hops`, follows trust only in its direction, and breaks ties between shortest paths by trust. `send` no longer bypasses the hop limit.
- Trust decays for intervals shorter than the half-life.
- A NaN energy or an unusable hop cost refuses the send; `set_trust` refuses NaN and returns whether it was stored.
- A path to or from an agent that does not exist is not found; lists of agents are sorted.
- README lists only what the crate does.
- A NaN trust step leaves trust unchanged. Before, a successful send with a NaN boost gave the link full trust.
