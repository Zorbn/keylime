use std::collections::HashMap;

use crate::pool::{define_pool, Pooled};

#[derive(Debug, Clone, Copy)]
pub enum DiffEdit {
    Insert { b_index: usize, count: usize },
    Delete { count: usize },
    Substitute { b_index: usize, count: usize },
    Match { count: usize },
}

define_pool!(DIFF_EDIT_POOL, UTF16_POOL_ITEMS, Vec<DiffEdit>);

struct FrontierRow {
    x: isize,
    history: Option<usize>,
}

struct HistoryNode {
    edit: DiffEdit,
    previous: Option<usize>,
}

pub fn myers_diff<T: PartialEq>(a: &[T], b: &[T]) -> Pooled<Vec<DiffEdit>> {
    let mut history_nodes = Vec::new();

    let mut history = get_history(a, b, &mut history_nodes);
    let mut individual_edits = DIFF_EDIT_POOL.new_item();

    while let Some(current) = history {
        let current = &history_nodes[current];

        individual_edits.push(current.edit);
        history = current.previous;
    }

    let mut edits = DIFF_EDIT_POOL.new_item();

    for edit in individual_edits.iter().rev() {
        merge_edit(&mut edits, *edit);
    }

    edits
}

fn get_history<T: PartialEq>(a: &[T], b: &[T], history_nodes: &mut Vec<HistoryNode>) -> Option<usize> {
    let mut frontier = HashMap::new();
    frontier.insert(1, FrontierRow {
        x: 0,
        history: None,
    });

    let width = a.len() as isize;
    let height = b.len() as isize;

    for d in 0..width + height + 1 {
        for k in (-d..=d).step_by(2) {
            let do_go_down = k == -d || (k != d && frontier[&(k - 1)].x < frontier[&(k + 1)].x);

            let (mut x, mut history) = if do_go_down {
                let previous_frontier = &frontier[&(k + 1)];
                (previous_frontier.x, previous_frontier.history)
            } else {
                let previous_frontier = &frontier[&(k - 1)];
                (previous_frontier.x + 1, previous_frontier.history)
            };

            let mut y = x - k;

            if 1 <= y && y <= height && do_go_down {
                history_nodes.push(HistoryNode {
                    edit: DiffEdit::Insert { b_index: (y - 1) as usize, count: 1 },
                    previous: history,
                });

                history = Some(history_nodes.len() - 1);
            } else if 1 <= x && x <= width {
                history_nodes.push(HistoryNode {
                    edit: DiffEdit::Delete { count: 1 },
                    previous: history,
                });

                history = Some(history_nodes.len() - 1);
            }

            while x < width && y < height && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;

                history_nodes.push(HistoryNode {
                    edit: DiffEdit::Match { count: 1 },
                    previous: history,
                });

                history = Some(history_nodes.len() - 1);
            }

            if x >= width && y >= height {
                return history;
            } else {
                frontier.insert(k, FrontierRow { x, history });
            }
        }
    }

    unreachable!()
}

fn merge_edit(edits: &mut Vec<DiffEdit>, edit: DiffEdit) {
    if let Some(last_edit) = edits.last_mut() {
        match last_edit {
            DiffEdit::Insert { b_index, count } => {
                if let DiffEdit::Insert {
                    b_index: next_b_index,
                    ..
                } = edit
                {
                    if next_b_index == *b_index + 1 {
                        *count += 1;
                        return;
                    }
                }
            }
            DiffEdit::Delete { count } => {
                if let DiffEdit::Insert { b_index, count: 1 } = edit {
                    if *count == 1 {
                        *last_edit = DiffEdit::Substitute { b_index, count: 1 };

                        return;
                    }
                }

                if let DiffEdit::Delete { .. } = edit {
                    *count += 1;
                    return;
                }
            }
            DiffEdit::Substitute { b_index, count } => {
                if let DiffEdit::Substitute {
                    b_index: next_b_index,
                    ..
                } = edit
                {
                    if next_b_index == *b_index + 1 {
                        *count += 1;
                        return;
                    }
                }
            }
            DiffEdit::Match { count } => {
                if let DiffEdit::Match { .. } = edit {
                    *count += 1;
                    return;
                }
            }
        }
    }

    edits.push(edit);
}
