# plato-relay

[![crates.io](https://img.shields.io/crates/v/plato-relay)](https://crates.io/crates/plato-relay) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)


Mycorrhizal I2I relay — routing through trust-weighted agent connections.

## The Metaphor

Mycorrhizal networks connect trees underground, sharing nutrients and information. Plato Relay borrows the picture: agents, and directed trust links between them.

## Features

- **Trust Routing** — a message takes the path with the fewest hops; among equals, the most trusted
- **Trust Changes** — links used by a delivery gain trust; `decay_all_trust` halves it each half-life
- **Energy** — each hop costs the sender energy

It is one table in memory. It does not open network connections, broadcast, or apply backpressure.

## Installation

```bash
cargo add plato-relay
```

## Use

```rust
use plato_relay::{Message, RelayNetwork};

let mut network = RelayNetwork::new();
network.add_agent(1, 10.0);
network.add_agent(2, 10.0);
network.set_trust(1, 2, 0.8);
let result = network.send(Message::new(1, 2, "hello"));
assert!(result.delivered);
assert_eq!(result.path, vec![1, 2]);
```

## Part of the Cocapn Fleet

Meant for the fleet's Instance-to-Instance protocol.

## License

MIT