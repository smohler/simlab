//! What one ldr routing reads off the lab, each figure worked out once when first asked: the
//! experiments' keys and tails, and each instrument's queue in prw's order with when each entry
//! would start there.

use super::history::{History, Out};
use super::lasting::Item;
use super::pools::Keys;
use super::reach::tails;
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, EntryId, ExpId, NodeId};
use crate::parameters::Hours;
use crate::scheduler::RouteCtx;
use std::cell::RefCell;
use std::rc::Rc;

/// An instrument's queue as `(key, entry, minutes before it)`, in prw's order.
type Order = Rc<Vec<(f64, EntryId, f64)>>;

/// One routing's view of the lab.
pub struct Lookup<'a> {
    pub ctx: &'a RouteCtx<'a>,
    pub history: &'a History,
    pub keys: Keys<'a>,
    tails: RefCell<Map<ExpId, Rc<Vec<f64>>>>,
    free: RefCell<Map<NodeId, f64>>,
    /// Per instrument: its queue's `(key, entry)` in prw's order, and the minutes before each.
    ahead: RefCell<Map<NodeId, Order>>,
}

impl<'a> Lookup<'a> {
    pub fn new(ctx: &'a RouteCtx<'a>, history: &'a History, keys: Keys<'a>) -> Self {
        Self { ctx, history, keys, tails: RefCell::default(), free: RefCell::default(), ahead: RefCell::default() }
    }

    /// The tail of `exp`'s step `step`: the longest chain of planned minutes after it.
    pub fn tail(&self, exp: ExpId, step: u16) -> f64 {
        let known = self.tails.borrow().get(&exp).cloned();
        let tails = known.unwrap_or_else(|| {
            let t = Rc::new(tails(&self.ctx.exps.get(exp).plan));
            self.tails.borrow_mut().insert(exp, Rc::clone(&t));
            t
        });
        tails.get(usize::from(step)).copied().unwrap_or(0.0)
    }

    /// When `node` can start something new, as the rule knows it: what is in service or under
    /// repair, then the work travelling there.
    pub fn free(&self, node: NodeId) -> f64 {
        if let Some(&known) = self.free.borrow().get(&node) {
            return known;
        }
        let server = &self.ctx.lab.servers.list[node];
        let free = self.ctx.now + self.history.residual(server, node, self.ctx.now) + server.inbound_minutes;
        self.free.borrow_mut().insert(node, free);
        free
    }

    /// The hours in which `node` may start a step of `exp`.
    pub fn hours(&self, node: NodeId, exp: ExpId) -> Hours {
        self.ctx.lab.graph.nodes[node].ops.start_hours(self.ctx.lab.layout.hours, self.history.under_way(exp))
    }

    /// `node`'s queue in prw's order (by key, ties in join order), each entry with its item.
    pub fn queue(&self, node: NodeId) -> Vec<(Item, &'a Entry)> {
        let item = |e: &'a Entry| (Item { key: self.keys.of(e.exp), minutes: e.minutes, avail: self.ctx.now, hours: self.hours(node, e.exp) }, e);
        let mut queue: Vec<(Item, &Entry)> = self.ctx.lab.servers.list[node].queue.iter().map(item).collect();
        queue.sort_by(|a, b| a.0.key.total_cmp(&b.0.key));
        queue
    }

    /// When queued `o` of `exp` starts at its instrument in prw's order, nothing further arriving.
    pub fn start_at(&self, exp: ExpId, o: &Out) -> f64 {
        let order = self.order(o.node);
        let at = order.partition_point(|&(k, id, _)| (k, id) < (self.keys.of(exp), o.id));
        self.free(o.node) + order[at].2
    }

    /// `node`'s queue as `(key, entry, minutes before it)`, in prw's order, closed by an end
    /// mark holding the whole queue's minutes.
    fn order(&self, node: NodeId) -> Order {
        if let Some(known) = self.ahead.borrow().get(&node) {
            return Rc::clone(known);
        }
        let mut queue: Vec<(f64, EntryId, f64)> = self.ctx.lab.servers.list[node].queue.iter().map(|e| (self.keys.of(e.exp), e.id, e.minutes)).collect();
        queue.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut before = 0.0;
        queue.iter_mut().for_each(|q| (before, q.2) = (before + q.2, before));
        queue.push((f64::INFINITY, EntryId(u64::MAX), before));
        let order = Rc::new(queue);
        self.ahead.borrow_mut().insert(node, Rc::clone(&order));
        order
    }
}
