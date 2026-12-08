//! Recursive binary split-pane layout tree with resize, focus cycling, and collapse.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Orientation of a split divider between two pane subtrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAxis {
    /// Side-by-side panes separated by a vertical divider.
    Vertical,
    /// Stacked panes separated by a horizontal divider.
    Horizontal,
}

/// Binary tree representing nested split panes within one workspace tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PaneNode {
    Leaf(u64),
    Split {
        axis: SplitAxis,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl PaneNode {
    pub fn leaves(&self) -> Vec<u64> {
        let mut out = Vec::new();
        self.collect_leaves(&mut out);
        out
    }

    /// Rebuilds the split tree replacing each leaf ID using `map`.
    pub fn remap_leaves(&self, map: &HashMap<u64, u64>) -> Self {
        match self {
            Self::Leaf(id) => Self::Leaf(*map.get(id).unwrap_or(id)),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => Self::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(first.remap_leaves(map)),
                second: Box::new(second.remap_leaves(map)),
            },
        }
    }

    fn collect_leaves(&self, out: &mut Vec<u64>) {
        match self {
            Self::Leaf(id) => out.push(*id),
            Self::Split { first, second, .. } => {
                first.collect_leaves(out);
                second.collect_leaves(out);
            }
        }
    }

    pub fn leaf_count(&self) -> usize {
        match self {
            Self::Leaf(_) => 1,
            Self::Split { first, second, .. } => first.leaf_count() + second.leaf_count(),
        }
    }

    pub fn contains_leaf(&self, target_id: u64) -> bool {
        match self {
            Self::Leaf(id) => *id == target_id,
            Self::Split { first, second, .. } => {
                first.contains_leaf(target_id) || second.contains_leaf(target_id)
            }
        }
    }

    /// Replaces `target_id` with a split containing `target_id` and `new_id`.
    pub fn split_leaf(&mut self, target_id: u64, new_id: u64, axis: SplitAxis) -> bool {
        match self {
            Self::Leaf(id) if *id == target_id => {
                *self = Self::Split {
                    axis,
                    ratio: 0.5,
                    first: Box::new(Self::Leaf(target_id)),
                    second: Box::new(Self::Leaf(new_id)),
                };
                true
            }
            Self::Leaf(_) => false,
            Self::Split { first, second, .. } => {
                first.split_leaf(target_id, new_id, axis)
                    || second.split_leaf(target_id, new_id, axis)
            }
        }
    }

    /// Removes `target_id` and promotes its sibling subtree, returning `None` when empty.
    pub fn remove_leaf(self, target_id: u64) -> Option<Self> {
        match self {
            Self::Leaf(id) => (id != target_id).then_some(Self::Leaf(id)),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => match (first.remove_leaf(target_id), second.remove_leaf(target_id)) {
                (None, None) => None,
                (Some(rem), None) | (None, Some(rem)) => Some(rem),
                (Some(f), Some(s)) => Some(Self::Split {
                    axis,
                    ratio,
                    first: Box::new(f),
                    second: Box::new(s),
                }),
            },
        }
    }

    pub fn cycle_leaf(&self, current: u64, forward: bool) -> Option<u64> {
        let all = self.leaves();
        if all.len() <= 1 {
            return all.first().copied();
        }
        let pos = all.iter().position(|&id| id == current).unwrap_or(0);
        let next = if forward {
            (pos + 1) % all.len()
        } else if pos == 0 {
            all.len() - 1
        } else {
            pos - 1
        };
        Some(all[next])
    }

    /// Swaps two leaf pane IDs in place.
    pub fn swap_leaves(&mut self, a: u64, b: u64) {
        if a == b {
            return;
        }
        self.swap_inner(a, b);
    }

    fn swap_inner(&mut self, a: u64, b: u64) {
        match self {
            Self::Leaf(id) => {
                if *id == a {
                    *id = b;
                } else if *id == b {
                    *id = a;
                }
            }
            Self::Split { first, second, .. } => {
                first.swap_inner(a, b);
                second.swap_inner(a, b);
            }
        }
    }

    /// Updates the split ratio at a binary navigation path (`false` = first, `true` = second).
    pub fn set_ratio_at(&mut self, path: &[bool], new_ratio: f32) -> bool {
        match (self, path.split_first()) {
            (Self::Split { ratio, .. }, None) => {
                *ratio = new_ratio.clamp(0.18, 0.82);
                true
            }
            (Self::Split { first, second, .. }, Some((&go_second, rest))) => {
                if go_second {
                    second.set_ratio_at(rest, new_ratio)
                } else {
                    first.set_ratio_at(rest, new_ratio)
                }
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_swaps_resizes_and_collapses_cleanly() {
        let mut root = PaneNode::Leaf(1);
        assert!(root.split_leaf(1, 2, SplitAxis::Vertical));
        assert!(root.split_leaf(2, 3, SplitAxis::Horizontal));
        assert_eq!(root.leaves(), vec![1, 2, 3]);
        assert!(root.set_ratio_at(&[], 0.65));
        root.swap_leaves(1, 3);
        assert_eq!(root.leaves(), vec![3, 2, 1]);
        let collapsed = root.remove_leaf(2).unwrap();
        assert_eq!(collapsed.leaves(), vec![3, 1]);
    }
}
