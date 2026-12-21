/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Setting notifications for Foundation key-value observation.

use super::{ns_dictionary, ns_string, NSUInteger};
use crate::dyld::{ConstantExports, HostConstant};
use crate::environment::ThreadId;
use crate::mem::MutVoidPtr;
use crate::objc::{id, msg, msg_class, nil, release, retain, Class, SEL};
use crate::Environment;
use std::collections::HashMap;
use std::rc::Rc;

pub const CONSTANTS: ConstantExports = &[
    ("_NSKeyValueChangeKindKey", HostConstant::NSString("kind")),
    ("_NSKeyValueChangeNewKey", HostConstant::NSString("new")),
    ("_NSKeyValueChangeOldKey", HostConstant::NSString("old")),
    (
        "_NSKeyValueChangeIndexesKey",
        HostConstant::NSString("indexes"),
    ),
    (
        "_NSKeyValueChangeNotificationIsPriorKey",
        HostConstant::NSString("notificationIsPrior"),
    ),
];

const NEW: NSUInteger = 1;
const OLD: NSUInteger = 2;
const INITIAL: NSUInteger = 4;
const PRIOR: NSUInteger = 8;

// Both endpoints are weak. Each registration gets its own identity so removing
// and re-adding an observer during a callback cannot deliver it a stale event.
#[derive(Clone)]
struct Subscription {
    token: u64,
    root: id,
    observer: id,
    path: String,
    options: NSUInteger,
    context: MutVoidPtr,
    links: Vec<Link>,
}

#[derive(Clone)]
struct Link {
    object: id,
    key: Rc<str>,
    automatic: bool,
    setters: [Option<SEL>; 2],
}

struct Change {
    thread: ThreadId,
    object: id,
    key: String,
    depth: usize,
    // One old value per registration, since paths can share a prefix.
    previous: Vec<(u64, id)>,
}

#[derive(Default)]
pub(crate) struct State {
    next: u64,
    subscriptions: Vec<Subscription>,
    setters: HashMap<(id, SEL), Rc<str>>,
    changes: Vec<Change>,
}

impl State {
    fn refresh(&mut self) {
        self.setters.clear();
        for sub in &self.subscriptions {
            for link in &sub.links {
                if link.automatic {
                    for setter in link.setters.iter().flatten() {
                        self.setters
                            .insert((link.object, *setter), link.key.clone());
                    }
                }
            }
        }
    }

    pub(crate) fn forget(&mut self, object: id) {
        if self.subscriptions.is_empty() {
            return;
        }
        let count = self.subscriptions.len();
        self.subscriptions
            .retain(|sub| sub.root != object && sub.observer != object);
        let mut changed = self.subscriptions.len() != count;
        for sub in &mut self.subscriptions {
            if let Some(index) = sub.links.iter().position(|link| link.object == object) {
                sub.links.truncate(index);
                changed = true;
            }
        }
        if changed {
            self.refresh();
        }
    }

    #[inline]
    pub(crate) fn setter(&self, receiver: id, selector: SEL) -> Option<Rc<str>> {
        if self.setters.is_empty() {
            return None;
        }
        self.setters.get(&(receiver, selector)).cloned()
    }

    pub(crate) fn remove(
        &mut self,
        root: id,
        observer: id,
        path: &str,
        context: Option<MutVoidPtr>,
    ) {
        self.subscriptions.retain(|s| {
            s.root != root
                || s.observer != observer
                || s.path != path
                || context.is_some_and(|ctx| ctx != s.context)
        });
        self.refresh();
    }

    fn subscription(&self, token: u64) -> Option<Subscription> {
        self.subscriptions
            .iter()
            .find(|s| s.token == token)
            .cloned()
    }
}

fn links(env: &mut Environment, mut object: id, path: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut components = path.split('.').peekable();
    while let Some(key) = components.next() {
        if object == nil || key.is_empty() {
            break;
        }
        let name = ns_string::from_rust_string(env, key.to_owned());
        let class: Class = msg![env; object class];
        let automatic = msg![env; class automaticallyNotifiesObserversForKey:name];
        let mut chars = key.chars();
        let capitalized = chars.next().unwrap().to_uppercase().collect::<String>() + chars.as_str();
        let setters = [
            env.objc.lookup_selector(&format!("set{capitalized}:")),
            env.objc.lookup_selector(&format!("_set{capitalized}:")),
        ];
        links.push(Link {
            object,
            key: Rc::from(key),
            automatic,
            setters,
        });
        if components.peek().is_some() {
            object = msg![env; object valueForKey:name];
        }
        release(env, name);
    }
    links
}

pub(super) fn add(
    env: &mut Environment,
    root: id,
    observer: id,
    path: id,
    options: NSUInteger,
    context: MutVoidPtr,
) {
    if root == nil || observer == nil || path == nil {
        return;
    }
    let path = ns_string::to_rust_string(env, path).into_owned();
    if path.split('.').any(str::is_empty) {
        return;
    }
    let links = links(env, root, &path);
    let state = &mut env.objc.observations;
    state.next += 1;
    let sub = Subscription {
        token: state.next,
        root,
        observer,
        path,
        options,
        context,
        links,
    };
    state.subscriptions.push(sub.clone());
    state.refresh();
    if options & INITIAL != 0 {
        notify(env, &sub, None, false);
    }
}

fn read_value(env: &mut Environment, sub: &Subscription) -> id {
    let path = ns_string::from_rust_string(env, sub.path.clone());
    let root = sub.root;
    let value: id = msg![env; root valueForKeyPath:path];
    release(env, path);
    if value == nil {
        msg_class![env; NSNull null]
    } else {
        value
    }
}

fn notify(env: &mut Environment, sub: &Subscription, old: Option<id>, prior: bool) {
    let kind: id = msg_class![env; NSNumber numberWithUnsignedInt:1u32];
    let mut fields = vec![(ns_string::get_static_str(env, "kind"), kind)];
    if let Some(old) = old.filter(|_| sub.options & OLD != 0) {
        fields.push((ns_string::get_static_str(env, "old"), old));
    }
    if prior {
        let yes: id = msg_class![env; NSNumber numberWithBool:true];
        fields.push((ns_string::get_static_str(env, "notificationIsPrior"), yes));
    } else if sub.options & NEW != 0 {
        let new = read_value(env, sub);
        fields.push((ns_string::get_static_str(env, "new"), new));
    }
    let change = ns_dictionary::dict_from_keys_and_objects(env, &fields);
    let path = ns_string::from_rust_string(env, sub.path.clone());
    // A getter can itself remove a registration.
    if env
        .objc
        .observations
        .subscriptions
        .iter()
        .any(|s| s.token == sub.token)
    {
        let observer = sub.observer;
        () = msg![env; observer observeValueForKeyPath:path ofObject:(sub.root) change:change context:(sub.context)];
    }
    release(env, path);
    release(env, change);
}

pub(crate) fn begin(env: &mut Environment, object: id, key: &str, automatic: bool) {
    let thread = env.current_thread;
    let state = &mut env.objc.observations;
    if let Some(change) = state
        .changes
        .iter_mut()
        .find(|c| c.object == object && c.thread == thread && c.key == key)
    {
        change.depth += 1;
        return;
    }
    let tokens: Vec<_> = state
        .subscriptions
        .iter()
        .filter(|s| {
            s.links.iter().any(|link| {
                link.object == object && link.key.as_ref() == key && (!automatic || link.automatic)
            })
        })
        .map(|s| s.token)
        .collect();
    if tokens.is_empty() {
        return;
    }
    state.changes.push(Change {
        object,
        key: key.to_owned(),
        thread,
        depth: 1,
        previous: Vec::new(),
    });
    let mut previous = Vec::with_capacity(tokens.len());
    for token in tokens {
        let Some(sub) = env.objc.observations.subscription(token) else {
            continue;
        };
        let old = if sub.options & OLD != 0 {
            let old = read_value(env, &sub);
            retain(env, old)
        } else {
            nil
        };
        previous.push((token, old));
        if sub.options & PRIOR != 0 {
            notify(env, &sub, Some(old), true);
        }
    }
    let change = env
        .objc
        .observations
        .changes
        .iter_mut()
        .find(|c| c.object == object && c.thread == thread && c.key == key);
    if let Some(change) = change {
        change.previous = previous;
    } else {
        for (_, old) in previous {
            release(env, old);
        }
    }
}

pub(crate) fn end(env: &mut Environment, object: id, key: &str) {
    let thread = env.current_thread;
    let changes = &mut env.objc.observations.changes;
    let Some(index) = changes
        .iter()
        .position(|c| c.object == object && c.thread == thread && c.key == key)
    else {
        return;
    };
    if changes[index].depth > 1 {
        changes[index].depth -= 1;
        return;
    }
    let change = changes.swap_remove(index);
    for (token, old) in change.previous {
        if let Some(sub) = env.objc.observations.subscription(token) {
            // Replacing an intermediate object moves observation to the new
            // object. A direct leaf assignment needs no registration changes.
            if sub.path.contains('.') {
                let updated = links(env, sub.root, &sub.path);
                let state = &mut env.objc.observations;
                if let Some(entry) = state.subscriptions.iter_mut().find(|s| s.token == token) {
                    entry.links = updated;
                    state.refresh();
                }
            }
            notify(env, &sub, Some(old), false);
        }
        release(env, old);
    }
}
