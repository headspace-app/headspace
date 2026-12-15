//! Commit graph layout.
//!
//! Input: commits in display order (children before parents, e.g. `git log --topo-order`),
//! each with its parent indices. Output: for every row, the lane of its dot and the line
//! segments to draw in that row. The UI draws row by row, so any page of rows can be rendered
//! without the rest of the graph.
//!
//! Lanes are not compacted: a lane keeps its column until its line ends, and freed columns are
//! reused from the left. This keeps lines straight, which reads best in long histories.

use serde::Serialize;

/// Number of distinct lane colors the UI defines (`--lane-0` … `--lane-7`).
pub const COLORS: u8 = 8;

/// A commit as the layout needs it.
#[derive(Debug, Clone)]
pub struct Node {
    /// Indices of the parents in the input order. Parents that are not in the input (shallow
    /// clones, filtered views) are left out by the caller.
    pub parents: Vec<u32>,
}

/// One line segment within a row. Lane numbers are columns; `top`/`bottom` are the row's
/// edges and `center` is the dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Edge {
    /// A line passing through the row: from `from` at the top to `to` at the bottom.
    Pass { from: u16, to: u16, color: u8 },
    /// A line from lane `from` at the top into this row's dot.
    In { from: u16, color: u8 },
    /// A line from this row's dot down to lane `to` at the bottom.
    Out { to: u16, color: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub lane: u16,
    pub color: u8,
    pub edges: Vec<Edge>,
    /// Columns used in this row (for the graph column's width).
    pub width: u16,
}

#[derive(Debug, Clone, Copy)]
struct Lane {
    /// Row index of the commit this lane leads to.
    target: u32,
    color: u8,
}

/// Lay out the whole graph. Linear in the number of commits times active lanes.
pub fn layout(nodes: &[Node]) -> Vec<Row> {
    let mut lanes: Vec<Option<Lane>> = Vec::new();
    let mut rows = Vec::with_capacity(nodes.len());
    let mut next_color: u8 = 0;
    let mut new_color = || {
        let c = next_color;
        next_color = (next_color + 1) % COLORS;
        c
    };

    for (i, node) in nodes.iter().enumerate() {
        let i = i as u32;
        let mut edges = Vec::new();

        // Lanes that end in this commit (its children pointed here).
        let incoming: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter_map(|(l, lane)| lane.filter(|x| x.target == i).map(|_| l))
            .collect();

        // The dot goes in the leftmost incoming lane, or the first free column (a branch tip).
        let (lane, color) = match incoming.first() {
            Some(&l) => (l, lanes[l].unwrap().color),
            None => {
                let l = first_free(&lanes);
                (l, new_color())
            }
        };

        for &l in &incoming {
            edges.push(Edge::In {
                from: l as u16,
                color: lanes[l].unwrap().color,
            });
            lanes[l] = None;
        }

        // Lines passing by keep their column.
        for (l, lane) in lanes.iter().enumerate() {
            if let Some(x) = lane {
                edges.push(Edge::Pass {
                    from: l as u16,
                    to: l as u16,
                    color: x.color,
                });
            }
        }

        // Parents: the first continues in this lane (same color); others join an existing
        // lane already heading to that parent, or start a new one.
        for (p, &parent) in node.parents.iter().enumerate() {
            if parent <= i {
                continue; // Not in display order: ignore rather than draw upwards.
            }
            let existing = lanes
                .iter()
                .position(|x| x.is_some_and(|x| x.target == parent));
            let (to, c) = match existing {
                Some(l) => (l, lanes[l].unwrap().color),
                None => {
                    let l = if p == 0 && lanes.get(lane).is_none_or(|x| x.is_none()) {
                        lane
                    } else {
                        first_free(&lanes)
                    };
                    let c = if p == 0 { color } else { new_color() };
                    set(
                        &mut lanes,
                        l,
                        Lane {
                            target: parent,
                            color: c,
                        },
                    );
                    (l, c)
                }
            };
            edges.push(Edge::Out {
                to: to as u16,
                color: c,
            });
        }

        while lanes.last().is_some_and(|x| x.is_none()) {
            lanes.pop();
        }
        let width = edges
            .iter()
            .map(|e| match *e {
                Edge::Pass { from, to, .. } => from.max(to),
                Edge::In { from, .. } => from,
                Edge::Out { to, .. } => to,
            })
            .max()
            .unwrap_or(0)
            .max(lane as u16)
            + 1;
        rows.push(Row {
            lane: lane as u16,
            color,
            edges,
            width,
        });
    }
    rows
}

fn first_free(lanes: &[Option<Lane>]) -> usize {
    lanes
        .iter()
        .position(|x| x.is_none())
        .unwrap_or(lanes.len())
}

fn set(lanes: &mut Vec<Option<Lane>>, l: usize, lane: Lane) {
    if l >= lanes.len() {
        lanes.resize(l + 1, None);
    }
    lanes[l] = Some(lane);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes(parents: &[&[u32]]) -> Vec<Node> {
        parents
            .iter()
            .map(|p| Node {
                parents: p.to_vec(),
            })
            .collect()
    }

    #[test]
    fn linear_history_stays_in_lane_zero() {
        let rows = layout(&nodes(&[&[1], &[2], &[]]));
        assert!(rows.iter().all(|r| r.lane == 0 && r.width == 1));
        assert_eq!(rows[0].edges, vec![Edge::Out { to: 0, color: 0 }]);
        assert_eq!(
            rows[1].edges,
            vec![
                Edge::In { from: 0, color: 0 },
                Edge::Out { to: 0, color: 0 }
            ]
        );
        assert_eq!(rows[2].edges, vec![Edge::In { from: 0, color: 0 }]);
    }

    #[test]
    fn merge_opens_and_closes_a_side_lane() {
        // 0: merge(1, 2); 1: main(3); 2: side(3); 3: base
        let rows = layout(&nodes(&[&[1, 2], &[3], &[3], &[]]));
        assert_eq!(rows[0].lane, 0);
        assert_eq!(
            rows[0].edges,
            vec![Edge::Out { to: 0, color: 0 }, Edge::Out { to: 1, color: 1 }]
        );
        assert_eq!(rows[1].lane, 0);
        assert!(rows[1].edges.contains(&Edge::Pass {
            from: 1,
            to: 1,
            color: 1
        }));
        // Side commit in lane 1; its first parent (3) is already reached by lane 0.
        assert_eq!(rows[2].lane, 1);
        assert!(rows[2].edges.contains(&Edge::Out { to: 0, color: 0 }));
        // Base: one incoming line, everything closed.
        assert_eq!(rows[3].edges, vec![Edge::In { from: 0, color: 0 }]);
        assert_eq!(rows[3].width, 1);
    }

    #[test]
    fn two_branch_tips_get_separate_lanes_and_colors() {
        // 0: tip A(2); 1: tip B(2); 2: base
        let rows = layout(&nodes(&[&[2], &[2], &[]]));
        assert_eq!((rows[0].lane, rows[1].lane), (0, 1));
        assert_ne!(rows[0].color, rows[1].color);
        // B joins A's lane at the base.
        assert!(rows[1].edges.contains(&Edge::Out { to: 0, color: 0 }));
        assert_eq!(rows[2].edges, vec![Edge::In { from: 0, color: 0 }]);
    }

    #[test]
    fn freed_columns_are_reused() {
        // 0: merge(1,2); 1: (3); 2: (3); 3: tip-less commit with new side branch merge(4,5) ...
        let rows = layout(&nodes(&[&[1, 2], &[3], &[3], &[4, 5], &[6], &[6], &[]]));
        assert_eq!(rows[5].lane, 1, "second side branch reuses column 1");
        assert!(rows.iter().all(|r| r.width <= 2));
    }

    #[test]
    fn large_linear_history_is_fast_enough() {
        let n = 100_000u32;
        let input: Vec<Node> = (0..n)
            .map(|i| Node {
                parents: if i + 1 < n { vec![i + 1] } else { vec![] },
            })
            .collect();
        let rows = layout(&input);
        assert_eq!(rows.len(), n as usize);
    }
}
