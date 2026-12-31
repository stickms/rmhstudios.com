//! `net/snapshot.ts` PvsCuller: what a viewer can see of a map (CM_ClusterPVS and the leaf lookup).

use super::snapshot::Pvs;
use crate::Vec3;
use source_formats::bsp::{BspFile, decompress_vis, find_leaf, vis_test};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct PvsCuller {
    bsp: Rc<BspFile>,
    rows: RefCell<HashMap<i32, Rc<[u8]>>>,
}

impl PvsCuller {
    /// `None` for a map without visibility data: everything is seen.
    pub fn new(bsp: Rc<BspFile>) -> Option<Self> {
        bsp.visibility.as_ref().is_some_and(|v| v.num_clusters > 0).then(|| Self { bsp, rows: Default::default() })
    }
}

impl Pvs for PvsCuller {
    fn cluster_at(&self, point: Vec3) -> i32 {
        let leaf = find_leaf(&self.bsp, point, 0);
        self.bsp.leafs.cluster.get(leaf).map_or(-1, |&c| i32::from(c))
    }

    fn visible(&self, from: i32, cluster: i32) -> bool {
        let Some(vis) = &self.bsp.visibility else { return true };
        if from < 0 {
            return true;
        }
        let row = self.rows.borrow_mut().entry(from).or_insert_with(|| decompress_vis(vis, from, 0).into()).clone();
        vis_test(&row, cluster)
    }
}
