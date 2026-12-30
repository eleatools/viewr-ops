//! Finds places for nodes: linked ones close together, and all of them apart.

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
};
use viewr::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// The length that links tend to, which is the unit of everything here, and how far away nodes still push each other.
pub(super) const LINK: f32 = 90.0;
const REACH: f32 = 3.0 * LINK;
/// How strongly everything is drawn to the middle, so that parts without a link between them stay together.
const INWARD: f32 = 0.06;
/// How far a node moves in one step, at first, at the end, when only something was added, and by how much that falls with each step.
const HOT: f32 = LINK;
const COLD: f32 = 0.4;
const WARM: f32 = 0.25 * LINK;
const COOLING: f32 = 0.975;
/// How many pairs of nodes are looked at in a frame, about. A small graph is laid out before it is first drawn.
const PAIRS: usize = 3_000_000;
/// The angle that spreads points evenly over a disc.
const GOLDEN: f32 = 2.399_963_2;

/// The places of the nodes of a graph, kept from frame to frame.
#[derive(Debug)]
pub(super) struct Places<K> {
    /// By what the app knows them by, so that they stay when others come and go.
    known: HashMap<K, usize>,
    pub at: Vec<Pos2>,
    /// The user put it there.
    held: Vec<bool>,
    /// What the nodes and links were when this was worked out.
    signature: u64,
    heat: f32,
}

impl<K> Default for Places<K> {
    fn default() -> Self {
        Self { known: HashMap::new(), at: Vec::new(), held: Vec::new(), signature: 0, heat: 0.0 }
    }
}

impl<K: Hash + Eq + Clone> Places<K> {
    /// Takes over the nodes and links as they are now, and works on their places. Returns whether there is more to do.
    pub fn update(&mut self, keys: Vec<K>, links: &[(usize, usize)]) -> bool {
        // The same numbers in every run, unlike those of a `HashMap`.
        let mut hasher = std::hash::DefaultHasher::new();
        (&keys, links).hash(&mut hasher);
        let signature = hasher.finish();
        if self.signature != signature || self.at.len() != keys.len() {
            self.signature = signature;
            self.take(keys, links);
        }
        if self.heat <= COLD || self.at.len() < 2 {
            return false;
        }
        let mut pairs = 0;
        while pairs < PAIRS {
            pairs += self.step(links);
            self.heat *= COOLING;
            if self.heat <= COLD {
                return false;
            }
        }
        true
    }

    fn take(&mut self, keys: Vec<K>, links: &[(usize, usize)]) {
        let before = std::mem::take(&mut self.known);
        let place = |key: &K| before.get(key).map(|i| (self.at[*i], self.held[*i]));
        let old: Vec<_> = keys.iter().map(place).collect();
        let fresh = old.iter().all(Option::is_none);
        let mut near: Vec<Vec<usize>> = vec![Vec::new(); keys.len()];
        for (a, b) in links {
            near[*a].push(*b);
            near[*b].push(*a);
        }
        // Each starts beside what it is linked to, going through the graph from one to the next.
        let mut rank = vec![usize::MAX; keys.len()];
        let mut order = Vec::with_capacity(keys.len());
        for first in 0..keys.len() {
            if rank[first] != usize::MAX {
                continue;
            }
            let mut at = order.len();
            rank[first] = at;
            order.push(first);
            while at < order.len() {
                for next in &near[order[at]] {
                    if rank[*next] == usize::MAX {
                        rank[*next] = order.len();
                        order.push(*next);
                    }
                }
                at += 1;
            }
        }
        let start = |i: usize| {
            let (r, a) = ((rank[i] as f32 + 0.5).sqrt() * LINK / 2.0, rank[i] as f32 * GOLDEN);
            let spread = vec2(a.cos(), a.sin());
            if fresh {
                return Pos2::ZERO + spread * r;
            }
            // One that is new to a graph that is there already comes in beside its neighbour.
            let beside = near[i].iter().find_map(|n| old[*n]).map(|(at, _)| at);
            beside.map_or(Pos2::ZERO + spread * r, |at| at + spread * LINK / 2.0)
        };
        self.at = (0..keys.len()).map(|i| old[i].map_or_else(|| start(i), |(at, _)| at)).collect();
        self.held = old.iter().map(|old| old.is_some_and(|(_, held)| held)).collect();
        self.known = keys.into_iter().enumerate().map(|(i, key)| (key, i)).collect();
        self.heat = if fresh { HOT } else { self.heat.max(WARM) };
    }

    /// Moves every node a little: away from those around it, towards those it is linked to, and to the middle. Returns how
    /// many pairs it looked at.
    fn step(&mut self, links: &[(usize, usize)]) -> usize {
        let mut pairs = links.len() + self.at.len();
        let cell = |at: Pos2| ((at.x / REACH).floor() as i32, (at.y / REACH).floor() as i32);
        // By their place in a sorted list, as a `HashMap` gives them in another order every time.
        let mut cells: Vec<_> = self.at.iter().enumerate().map(|(i, at)| (cell(*at), i)).collect();
        cells.sort_unstable();
        let mut force = vec![Vec2::ZERO; self.at.len()];
        for (i, at) in self.at.iter().enumerate() {
            let (x, y) = cell(*at);
            for column in x - 1..=x + 1 {
                // The cells of a column are next to each other.
                let from = cells.partition_point(|c| c.0 < (column, y - 1));
                for (_, j) in cells[from..].iter().take_while(|c| c.0 <= (column, y + 1)) {
                    pairs += 1;
                    let away = *at - self.at[*j];
                    let far = away.length_sq();
                    if i != *j && far < REACH * REACH {
                        // Two in the same place part in a direction of their own.
                        let away = if far < 1.0 { Vec2::angled((i * 7 + j) as f32) } else { away };
                        force[i] += away * (LINK * LINK / far.max(1.0));
                    }
                }
            }
            force[i] -= at.to_vec2() * INWARD * LINK / 10.0;
        }
        for (a, b) in links {
            let to = self.at[*b] - self.at[*a];
            let pull = to * (to.length() / LINK);
            force[*a] += pull;
            force[*b] -= pull;
        }
        for (i, force) in force.into_iter().enumerate() {
            let length = force.length();
            if length > 0.0 && length.is_finite() && !self.held[i] {
                self.at[i] += force * (length.min(self.heat) / length);
            }
        }
        pairs
    }

    /// Puts a node somewhere, where it stays.
    pub fn hold(&mut self, i: usize, at: Pos2) {
        (self.at[i], self.held[i]) = (at, true);
    }

    /// The part of the plane that all of them are in.
    pub fn bounds(&self) -> Rect {
        let around = Rect::from_points(&self.at);
        if around.is_finite() { around } else { Rect::from_center_size(pos2(0.0, 0.0), Vec2::ZERO) }
    }
}
