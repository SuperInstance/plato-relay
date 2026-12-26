#![allow(clippy::needless_range_loop)]
use plato_relay::*;

fn rng(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

#[test]
fn paths_match_brute_force() {
    // (hops, product of trust) of the best simple path along directed trust
    fn walk(
        t: &[[f32; 5]; 5],
        at: usize,
        seen: u32,
        hops: u32,
        p: f32,
        max: u32,
        best: &mut Vec<Option<(u32, f32)>>,
    ) {
        if best[at].is_none_or(|(h, q)| hops < h || (hops == h && p > q)) {
            best[at] = Some((hops, p));
        }
        for n in 0..5 {
            if hops < max && t[at][n] > 0.0 && seen & (1 << n) == 0 {
                walk(t, n, seen | 1 << n, hops + 1, p * t[at][n], max, best);
            }
        }
    }
    let mut s = 9;
    for _ in 0..300 {
        let mut net = RelayNetwork::new();
        let mut t = [[0.0f32; 5]; 5];
        for i in 0..5 {
            net.add_agent(i, 10.0);
        }
        for a in 0..5 {
            for b in 0..5 {
                if a != b && rng(&mut s).is_multiple_of(3) {
                    t[a][b] = (1 + rng(&mut s) % 10) as f32 / 10.0;
                    let _ = net.set_trust(a as u32, b as u32, t[a][b]);
                }
            }
        }
        let max = (rng(&mut s) % 4) as u32;
        let mut best = vec![None; 5];
        walk(&t, 0, 1, 0, 1.0, max, &mut best);
        for to in 1..5 {
            let got = net.find_path(0, to as u32, max).map(|p| {
                let q = p
                    .windows(2)
                    .map(|w| t[w[0] as usize][w[1] as usize])
                    .product::<f32>();
                (p.len() as u32 - 1, q)
            });
            match (got, best[to]) {
                (None, None) => {}
                (Some(g), Some(b)) => {
                    assert!(g.0 == b.0 && (g.1 - b.1).abs() < 1e-5, "{g:?} {b:?} {t:?}")
                }
                other => panic!("{other:?} max={max} {t:?}"),
            }
        }
    }
}

#[test]
fn short_intervals_still_decay() {
    let mut net = RelayNetwork::new();
    let _ = net.set_trust(1, 2, 1.0);
    for _ in 0..10 {
        net.decay_all_trust(3599);
    }
    let want = 0.5f64.powf(35990.0 / 3600.0) as f32;
    assert!((net.trust(1, 2) - want).abs() < 1e-6);
}

#[test]
fn not_a_number_sends_nothing() {
    for (energy, hop_cost) in [(f32::NAN, 0.1), (10.0, f32::NAN)] {
        let mut net = RelayNetwork::with_config(hop_cost, 0.02, 0.01, 0.02, 3600);
        net.add_agent(1, energy);
        net.add_agent(2, 1.0);
        let _ = net.set_trust(1, 2, 0.5);
        assert!(!net.send(Message::new(1, 2, "x")).delivered);
    }
    let mut net = RelayNetwork::new();
    let _ = net.set_trust(1, 2, f32::NAN);
    assert_eq!(net.average_trust(), 0.0);
}

#[test]
fn the_largest_hop_limit_does_not_panic() {
    let mut net = RelayNetwork::new();
    net.add_agent(1, 1.0);
    net.add_agent(2, 1.0);
    assert_eq!(net.find_path(1, 2, u32::MAX), None);
}

#[test]
fn a_nan_trust_step_leaves_trust_alone() {
    let mut network = plato_relay::RelayNetwork::with_config(0.1, 0.02, f32::NAN, f32::NAN, 3600);
    network.set_trust(1, 2, 0.5);
    network.boost_trust(1, 2);
    assert_eq!(network.trust(1, 2), 0.5);
    network.degrade_trust(1, 2);
    assert_eq!(network.trust(1, 2), 0.5);
}
