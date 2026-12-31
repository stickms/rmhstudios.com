//! A static bounding-volume hierarchy over items with boxes (world/bvh.ts): displacement triangles and static-prop
//! convex pieces. Median split on the longest axis; a query takes a swept box and allocates nothing.

use std::cmp::Ordering;

#[derive(Clone, Debug, Default)]
struct Node {
    min: [f64; 3],
    max: [f64; 3],
    /// Index of the right child (the left is the next node); `None` for a leaf.
    right: Option<usize>,
    first: usize,
    count: usize,
}

/// The tree. `visit` callbacks return true to stop.
#[derive(Clone, Debug, Default)]
pub struct AabbBvh {
    nodes: Vec<Node>,
    /// Item ids in leaf order.
    order: Vec<usize>,
}

/// The depth of the traversal's stack.
const STACK: usize = 128;

struct Build<'a> {
    mins: &'a [[f64; 3]],
    maxs: &'a [[f64; 3]],
    centroid: Vec<[f64; 3]>,
    leaf_size: usize,
}

impl AabbBvh {
    pub fn new(mins: &[[f64; 3]], maxs: &[[f64; 3]], leaf_size: usize) -> Self {
        let count = mins.len().min(maxs.len());
        let mut tree = AabbBvh { nodes: Vec::new(), order: (0..count).collect() };
        if count == 0 {
            return tree;
        }
        let centroid = (0..count).map(|i| std::array::from_fn(|k| (mins[i][k] + maxs[i][k]) * 0.5)).collect();
        tree.build(&Build { mins, maxs, centroid, leaf_size }, 0, count);
        tree
    }

    pub fn item_count(&self) -> usize {
        self.order.len()
    }

    #[allow(clippy::needless_range_loop)] // `self` is written inside
    fn build(&mut self, b: &Build<'_>, start: usize, end: usize) -> usize {
        let node = self.nodes.len();
        self.nodes.push(Node::default());
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let mut cmin = [f64::INFINITY; 3];
        let mut cmax = [f64::NEG_INFINITY; 3];
        for i in start..end {
            let it = self.order[i];
            for k in 0..3 {
                if b.mins[it][k] < min[k] {
                    min[k] = b.mins[it][k];
                }
                if b.maxs[it][k] > max[k] {
                    max[k] = b.maxs[it][k];
                }
                let c = b.centroid[it][k];
                if c < cmin[k] {
                    cmin[k] = c;
                }
                if c > cmax[k] {
                    cmax[k] = c;
                }
            }
        }
        self.nodes[node].min = min;
        self.nodes[node].max = max;
        let n = end - start;
        if n <= b.leaf_size {
            self.nodes[node].first = start;
            self.nodes[node].count = n;
            return node;
        }
        let e: [f64; 3] = std::array::from_fn(|k| cmax[k] - cmin[k]);
        let axis = if e[0] >= e[1] && e[0] >= e[2] {
            0
        } else if e[1] >= e[2] {
            1
        } else {
            2
        };
        // Stable, as Array.prototype.sort is.
        self.order[start..end]
            .sort_by(|&a, &c| b.centroid[a][axis].partial_cmp(&b.centroid[c][axis]).unwrap_or(Ordering::Equal));
        let mid = start + (n >> 1);
        self.build(b, start, mid);
        let right = self.build(b, mid, end);
        self.nodes[node].right = Some(right);
        node
    }

    /// Visits every item whose box, grown by `ext`, the segment `start` to `start + delta` passes through.
    pub fn query(&self, start: [f64; 3], delta: [f64; 3], ext: [f64; 3], mut visit: impl FnMut(usize) -> bool) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = [0usize; STACK];
        let mut sp = 1;
        let inv: [f64; 3] = std::array::from_fn(|k| if delta[k] != 0.0 { 1.0 / delta[k] } else { 0.0 });
        'nodes: while sp > 0 {
            sp -= 1;
            let index = stack[sp];
            let node = &self.nodes[index];
            // Slab test of the segment against the grown node box.
            let mut tmin = 0.0;
            let mut tmax = 1.0;
            for k in 0..3 {
                let lo = node.min[k] - ext[k];
                let hi = node.max[k] + ext[k];
                if delta[k] == 0.0 {
                    if start[k] < lo || start[k] > hi {
                        continue 'nodes;
                    }
                } else {
                    let mut t1 = (lo - start[k]) * inv[k];
                    let mut t2 = (hi - start[k]) * inv[k];
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                    }
                    if t1 > tmin {
                        tmin = t1;
                    }
                    if t2 < tmax {
                        tmax = t2;
                    }
                    if tmin > tmax {
                        continue 'nodes;
                    }
                }
            }
            match node.right {
                None => {
                    for &item in &self.order[node.first..node.first + node.count] {
                        if visit(item) {
                            return;
                        }
                    }
                }
                Some(right) => {
                    if sp + 2 <= STACK {
                        stack[sp] = right;
                        stack[sp + 1] = index + 1;
                        sp += 2;
                    }
                }
            }
        }
    }

    /// Visits every item whose box overlaps the box given.
    pub fn query_box(&self, mins: [f64; 3], maxs: [f64; 3], visit: impl FnMut(usize) -> bool) {
        let c: [f64; 3] = std::array::from_fn(|k| (mins[k] + maxs[k]) * 0.5);
        let e = std::array::from_fn(|k| maxs[k] - c[k]);
        self.query(c, [0.0; 3], e, visit);
    }
}
