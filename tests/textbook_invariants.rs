//! Invariants stated in the README, pinned.
use plato_relay::{Message, RelayNetwork};

fn net() -> RelayNetwork {
    let mut n = RelayNetwork::new();
    for id in [0, 1, 2] {
        n.add_agent(id, 10.0);
    }
    n
}

#[test]
fn fewest_hops_beats_trust_product() {
    let mut n = net();
    n.set_trust(0, 1, 0.8);
    n.set_trust(1, 2, 0.6);
    n.set_trust(0, 2, 0.3);
    assert_eq!(n.find_path(0, 2, 4), Some(vec![0, 2])); // 0.3 direct > 0.48 detour, hops first
    n.set_trust(0, 2, 0.0);
    assert_eq!(n.find_path(0, 2, 4), Some(vec![0, 1, 2]));
    assert_eq!(n.find_path(0, 2, 1), None); // hop budget honoured
    assert_eq!(n.find_path(0, 0, 0), Some(vec![0]));
    assert_eq!(n.find_path(0, 99, 4), None);
}

#[test]
fn among_shortest_paths_max_trust_product_wins() {
    let mut n = RelayNetwork::new();
    for id in [0, 1, 2, 3] {
        n.add_agent(id, 10.0);
    }
    n.set_trust(0, 1, 0.9);
    n.set_trust(1, 3, 0.9); // product 0.81
    n.set_trust(0, 2, 0.5);
    n.set_trust(2, 3, 0.5); // product 0.25
    assert_eq!(n.find_path(0, 3, 4), Some(vec![0, 1, 3]));
    // Direction matters.
    assert_eq!(n.find_path(3, 0, 4), None);
}

#[test]
fn delivery_bookkeeping_and_refusals() {
    let mut n = net();
    n.set_trust(0, 1, 0.5);
    let r = n.send(Message::new(0, 1, "x"));
    assert!(r.delivered && (r.cost - 0.08).abs() < 1e-6);
    assert!((n.trust(0, 1) - 0.51).abs() < 1e-6);
    let before = n.agent(0).unwrap().energy;
    let r = n.send(Message::new(0, 2, "x")); // no path
    assert!(!r.delivered && r.path.is_empty() && r.cost == 0.0);
    assert_eq!(n.agent(0).unwrap().energy, before); // refusal changes nothing
}

#[test]
fn decay_halves_and_average_includes_zero_edges() {
    let mut n = net();
    n.set_trust(0, 1, 0.8);
    n.set_trust(0, 2, 0.0);
    assert_eq!(n.connection_count(), 1);
    assert!((n.average_trust() - 0.4).abs() < 1e-6); // zero edge in denominator
    n.decay_all_trust(3600);
    assert!((n.trust(0, 1) - 0.4).abs() < 1e-6);
    assert!(!n.set_trust(0, 1, f32::NAN));
}
