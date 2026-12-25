/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Selector-based NSUndoManager actions. A target is weak, its argument is retained.

use crate::frameworks::foundation::NSUInteger;
use crate::objc::{
    id, msg_send, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr, SEL,
};
use crate::Environment;

struct Action {
    target: id,
    selector: SEL,
    argument: id,
}
type Group = Vec<Action>;

#[derive(Default)]
struct Manager {
    undo: Vec<Group>,
    redo: Vec<Group>,
    group: Group,
    depth: NSUInteger,
    disabled: NSUInteger,
    undoing: bool,
    redoing: bool,
    limit: NSUInteger,
    manual: bool,
}
impl HostObject for Manager {}

fn discard(env: &mut Environment, actions: Group) {
    for action in actions {
        release(env, action.argument);
    }
}

fn finish_group(env: &mut Environment, this: id) {
    let m = env.objc.borrow_mut::<Manager>(this);
    if m.group.is_empty() || m.depth > 0 || m.undoing || m.redoing {
        return;
    }
    m.undo.push(std::mem::take(&mut m.group));
    let mut expired = Vec::new();
    if m.limit != 0 && m.undo.len() > m.limit as usize {
        for g in m.undo.drain(..m.undo.len() - m.limit as usize) {
            expired.extend(g);
        }
    }
    discard(env, expired);
}

fn perform(env: &mut Environment, this: id, redo: bool) {
    finish_group(env, this);
    let m = env.objc.borrow_mut::<Manager>(this);
    if m.undoing || m.redoing || m.depth > 0 {
        return;
    }
    let actions = if redo { m.redo.pop() } else { m.undo.pop() };
    let Some(actions) = actions else {
        return;
    };
    m.undoing = !redo;
    m.redoing = redo;
    retain(env, this);
    for Action {
        target,
        selector,
        argument,
    } in actions.into_iter().rev()
    {
        if env.objc.is_live_object(target) {
            () = msg_send(env, (target, selector, argument));
        }
        release(env, argument);
    }
    let m = env.objc.borrow_mut::<Manager>(this);
    m.undoing = false;
    m.redoing = false;
    let inverse = std::mem::take(&mut m.group);
    if !inverse.is_empty() {
        if redo {
            m.undo.push(inverse)
        } else {
            m.redo.push(inverse)
        }
    }
    release(env, this);
}

fn clear(env: &mut Environment, this: id, target: id) {
    let m = env.objc.borrow_mut::<Manager>(this);
    let mut expired = Vec::new();
    for g in m
        .undo
        .iter_mut()
        .chain(m.redo.iter_mut())
        .chain(std::iter::once(&mut m.group))
    {
        for action in std::mem::take(g) {
            if target == nil || action.target == target {
                expired.push(action)
            } else {
                g.push(action)
            }
        }
    }
    m.undo.retain(|g| !g.is_empty());
    m.redo.retain(|g| !g.is_empty());
    discard(env, expired);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation NSUndoManager: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Manager>::default(), &mut env.mem)
}
- (())dealloc {
    clear(env,this,nil);
    env.objc.dealloc_object(this,&mut env.mem);
}
- (bool)canUndo {
    let m=env.objc.borrow::<Manager>(this);
    !m.undo.is_empty() || !m.group.is_empty()
}
- (bool)canRedo { !env.objc.borrow::<Manager>(this).redo.is_empty() }
- (bool)isUndoing { env.objc.borrow::<Manager>(this).undoing }
- (bool)isRedoing { env.objc.borrow::<Manager>(this).redoing }
- (())undo { perform(env,this,false); }
- (())redo { perform(env,this,true); }
- (())removeAllActions { clear(env,this,nil); }
- (())removeAllActionsWithTarget:(id)target { if target!=nil {clear(env,this,target);} }
- (())beginUndoGrouping { env.objc.borrow_mut::<Manager>(this).depth+=1; }
- (())endUndoGrouping {
    let m=env.objc.borrow_mut::<Manager>(this);
    m.depth=m.depth.saturating_sub(1);
    finish_group(env,this);
}
- (NSUInteger)groupingLevel { env.objc.borrow::<Manager>(this).depth }
- (NSUInteger)levelsOfUndo { env.objc.borrow::<Manager>(this).limit }
- (())setLevelsOfUndo:(NSUInteger)limit { env.objc.borrow_mut::<Manager>(this).limit=limit; }
- (bool)groupsByEvent { !env.objc.borrow::<Manager>(this).manual }
- (())setGroupsByEvent:(bool)value { env.objc.borrow_mut::<Manager>(this).manual=!value; }
- (bool)isUndoRegistrationEnabled { env.objc.borrow::<Manager>(this).disabled==0 }
- (())disableUndoRegistration { env.objc.borrow_mut::<Manager>(this).disabled+=1; }
- (())enableUndoRegistration {
    let m=env.objc.borrow_mut::<Manager>(this);
    m.disabled=m.disabled.saturating_sub(1);
}
- (())registerUndoWithTarget:(id)target selector:(SEL)selector object:(id)argument {
    if target==nil || env.objc.borrow::<Manager>(this).disabled>0 {return;}
    retain(env,argument);
    let m=env.objc.borrow_mut::<Manager>(this);
    m.group.push(Action{target,selector,argument});
    if !m.undoing && !m.redoing {
        let old=std::mem::take(&mut m.redo);
        for group in old { discard(env,group); }
        finish_group(env,this);
    }
}
@end
};
