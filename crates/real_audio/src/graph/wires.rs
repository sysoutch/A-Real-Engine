//! How nodes are connected, and which of them sleep.
//!
//! Games make thousands of short sounds, and the page only tells that it forgot one when its
//! memory is cleaned up. Until then they are all here. So whatever cannot be heard until something
//! new happens sleeps: it is not calculated, and those that hear it do not look at it.

use super::node::Edge;
use super::Renderer;

/// So many nodes are thrown away with each block. Thousands at once would interrupt the sound.
const MOST_REMOVED: usize = 32;

/// Where the sound of a node goes.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Send {
    /// Its place in the list.
    pub to: usize,
    pub edge: Edge,
}

impl Renderer {
    pub(super) fn connect(&mut self, from: usize, to: usize, edge: Edge) {
        let send = Send { to, edge };
        let Some(node) = self.nodes[from].as_mut() else {
            return;
        };
        if node.is_over() || node.sends.contains(&send) {
            return;
        }
        node.sends.push(send);
        let is_awake = node.is_awake;
        if let Some(hearer) = self.nodes[to].as_mut() {
            match is_awake {
                true => hearer.hears.push(edge),
                false => hearer.sleeping += 1,
            }
        }
        if is_awake {
            self.is_changed = true;
            self.wake(to);
        }
    }

    /// From all that hear it if `to` is not known, and from all of their values too if `param` is not.
    pub(super) fn disconnect(&mut self, from: usize, to: Option<usize>, param: Option<usize>) {
        let Some(node) = self.nodes[from].as_mut() else {
            return;
        };
        let is_awake = node.is_awake;
        let ends = |send: &Send| {
            to.is_none_or(|to| send.to == to) && (param.is_none() || send.edge.param == param)
        };
        let (gone, stay) = std::mem::take(&mut node.sends).into_iter().partition(ends);
        node.sends = stay;
        self.cut(gone, is_awake);
    }

    /// Tells those at the other end that a node is not connected to them any more.
    fn cut(&mut self, sends: Vec<Send>, was_awake: bool) {
        for Send { to, edge } in sends {
            let Some(hearer) = self.nodes[to].as_mut() else {
                continue;
            };
            match was_awake {
                true => {
                    let at = hearer.hears.iter().position(|other| *other == edge);
                    at.into_iter().for_each(|at| {
                        hearer.hears.swap_remove(at);
                    });
                }
                false => hearer.sleeping -= 1,
            }
            self.look_at(to);
        }
    }

    /// Something may be heard of it again, and so of all that hear it.
    pub(super) fn wake(&mut self, place: usize) {
        let mut open = vec![place];
        while let Some(place) = open.pop() {
            let Some(node) = self.nodes[place].as_mut() else {
                continue;
            };
            if node.is_awake || node.is_over() {
                continue;
            }
            node.is_awake = true;
            self.order.push(place);
            self.is_changed = true;
            let sends = std::mem::take(&mut node.sends);
            for Send { to, edge } in &sends {
                if let Some(hearer) = self.nodes[*to].as_mut() {
                    hearer.sleeping -= 1;
                    hearer.hears.push(*edge);
                    open.push(*to);
                }
            }
            if let Some(node) = self.nodes[place].as_mut() {
                node.sends = sends;
            }
        }
    }

    pub(super) fn sleep(&mut self, place: usize) {
        let Some(node) = self.nodes[place].as_mut() else {
            return;
        };
        node.is_awake = false;
        let is_over = node.is_over();
        let sends = std::mem::take(&mut node.sends);
        if !is_over {
            node.sends = sends.clone();
            for Send { to, .. } in &sends {
                if let Some(hearer) = self.nodes[*to].as_mut() {
                    hearer.sleeping += 1;
                }
            }
        }
        // What is over never sounds again, so nobody has to wait for it.
        self.cut(sends, true);
        self.look_at(place);
    }

    pub(super) fn forget(&mut self, place: usize) {
        if let Some(node) = self.nodes[place].as_mut() {
            node.is_forgotten = true;
        }
        self.look_at(place);
    }

    /// Plans to throw it away if nobody needs it any more.
    fn look_at(&mut self, place: usize) {
        if self.nodes[place]
            .as_ref()
            .is_some_and(|node| node.is_done())
        {
            self.gone.push(place);
        }
    }

    pub(super) fn throw_away(&mut self) {
        for _ in 0..MOST_REMOVED {
            let Some(place) = self.gone.pop() else {
                return;
            };
            // It may be there twice, or was connected again.
            let Some(node) = self.nodes[place].take_if(|node| node.is_done()) else {
                continue;
            };
            self.places.remove(&node.id);
            self.free.push(place);
            for edge in &node.hears {
                if let Some(from) = self.nodes[edge.from].as_mut() {
                    from.sends.retain(|send| send.to != place);
                }
            }
            self.cut(node.sends, false);
        }
    }
}
