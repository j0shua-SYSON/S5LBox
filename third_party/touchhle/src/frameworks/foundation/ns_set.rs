/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The `NSSet` class cluster, including `NSMutableSet` and `NSCountedSet`.

use super::ns_array;
use super::ns_dictionary::DictionaryHostObject;
use super::ns_enumerator::{fast_enumeration_helper, NSFastEnumerationState};
use super::NSUInteger;
use crate::environment::Environment;
use crate::mem::{ConstPtr, MutPtr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, retain, ClassExports, HostObject, NSZonePtr, SEL,
};

// All three concrete sets use the same dictionary. Values are NSNull for
// ordinary sets and an NSNumber multiplicity for counted sets.
#[derive(Debug, Default)]
struct SetHostObject {
    dict: DictionaryHostObject,
    counted: bool,
}
impl HostObject for SetHostObject {}

fn member(env: &mut Environment, set: id, object: id) -> Option<(id, id)> {
    if object == nil {
        return None;
    }
    let hash: NSUInteger = msg![env; object hash];
    let dict = &env.objc.borrow::<SetHostObject>(set).dict;
    // Snapshot just this collision chain before calling guest isEqual:.
    let bucket = dict.map.get(&hash)?.clone();
    bucket.into_iter().find(|&(candidate, _)| {
        candidate == object || msg![env; candidate isEqual:object]
    })
}

fn insert(env: &mut Environment, set: id, object: id, amount: NSUInteger) {
    if object == nil || amount == 0 {
        return;
    }
    let value: id = if env.objc.borrow::<SetHostObject>(set).counted {
        let old: NSUInteger = msg![env; set countForObject:object];
        msg_class![env; NSNumber numberWithUnsignedInt:(old.saturating_add(amount))]
    } else {
        msg_class![env; NSNull null]
    };
    let mut dict = std::mem::take(&mut env.objc.borrow_mut::<SetHostObject>(set).dict);
    dict.insert(env, object, value, /* copy_key: */ false);
    env.objc.borrow_mut::<SetHostObject>(set).dict = dict;
}

fn add_array(env: &mut Environment, set: id, array: id) {
    let count: NSUInteger = msg![env; array count];
    for i in 0..count {
        let object: id = msg![env; array objectAtIndex:i];
        insert(env, set, object, 1);
    }
}

fn keys(env: &Environment, set: id) -> Vec<id> {
    env.objc.borrow::<SetHostObject>(set).dict.iter_keys().collect()
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSSet: NSObject

+ (id)allocWithZone:(NSZonePtr)zone {
    msg_class![env; _touchHLE_NSSet allocWithZone:zone]
}

+ (id)set {
    let set: id = msg![env; this new];
    autorelease(env, set)
}

+ (id)setWithArray:(id)array {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithArray:array];
    autorelease(env, new)
}

+ (id)setWithSet:(id)other {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithSet:other];
    autorelease(env, new)
}

+ (id)setWithObject:(id)object {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithObject:object];
    autorelease(env, new)
}

+ (id)setWithObjects:(ConstPtr<id>)objects count:(NSUInteger)count {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithObjects:objects count:count];
    autorelease(env, new)
}

+ (id)setWithObjects:(id)first, ...args {
    let new: id = msg![env; this alloc];
    let mut args = args.start();
    let mut next = first;
    while next != nil {
        insert(env, new, next, 1);
        next = args.next(env);
    }
    autorelease(env, new)
}

- (())makeObjectsPerformSelector:(SEL)sel {
    let objects: id = msg![env; this allObjects];
    () = msg![env; objects makeObjectsPerformSelector:sel];
}
- (())makeObjectsPerformSelector:(SEL)sel withObject:(id)arg {
    let objects: id = msg![env; this allObjects];
    () = msg![env; objects makeObjectsPerformSelector:sel withObject:arg];
}

- (id)initWithObject:(id)object {
    insert(env, this, object, 1);
    this
}

- (id)initWithObjects:(ConstPtr<id>)objects count:(NSUInteger)count {
    for i in 0..count {
        let object = env.mem.read(objects + i);
        insert(env, this, object, 1);
    }
    this
}

- (id)initWithObjects:(id)first, ...args {
    let mut args = args.start();
    let mut next = first;
    while next != nil {
        insert(env, this, next, 1);
        next = args.next(env);
    }
    this
}

- (id)initWithArray:(id)array {
    add_array(env, this, array);
    this
}

- (id)initWithSet:(id)other {
    let counted_class = env.objc.get_known_class("NSCountedSet", &mut env.mem);
    let copy_counts = env.objc.borrow::<SetHostObject>(this).counted
        && msg![env; other isKindOfClass:counted_class];
    let enumerator: id = msg![env; other objectEnumerator];
    loop {
        let object: id = msg![env; enumerator nextObject];
        if object == nil { break; }
        let amount = if copy_counts { msg![env; other countForObject:object] } else { 1 };
        insert(env, this, object, amount);
    }
    this
}

- (())dealloc {
    std::mem::take(&mut env.objc.borrow_mut::<SetHostObject>(this).dict).release(env);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    let new: id = msg_class![env; NSMutableSet alloc];
    msg![env; new initWithSet:this]
}

- (NSUInteger)count {
    env.objc.borrow::<SetHostObject>(this).dict.count
}

- (id)member:(id)object {
    member(env, this, object).map_or(nil, |(key, _)| key)
}

- (bool)containsObject:(id)object {
    let object: id = msg![env; this member:object];
    object != nil
}

- (id)anyObject {
    env.objc.borrow::<SetHostObject>(this).dict.iter_keys().next().unwrap_or(nil)
}

- (id)allObjects {
    // A returned array may outlive its set.
    let objects = keys(env, this);
    for &object in &objects { retain(env, object); }
    let array = ns_array::from_vec(env, objects);
    autorelease(env, array)
}

- (id)objectEnumerator {
    let array: id = msg![env; this allObjects];
    msg![env; array objectEnumerator]
}

- (NSUInteger)countByEnumeratingWithState:(MutPtr<NSFastEnumerationState>)state
                                  objects:(MutPtr<id>)stackbuf
                                    count:(NSUInteger)len {
    let objects = keys(env, this);
    fast_enumeration_helper(env, this, |_, idx| {
        objects.get(idx as usize).copied().unwrap_or(nil)
    }, state, stackbuf, len)
}

- (bool)intersectsSet:(id)other {
    keys(env, this).into_iter().any(|object| msg![env; other containsObject:object])
}

- (bool)isSubsetOfSet:(id)other {
    keys(env, this).into_iter().all(|object| msg![env; other containsObject:object])
}

- (bool)isEqualToSet:(id)other {
    let a: NSUInteger = msg![env; this count];
    let b: NSUInteger = msg![env; other count];
    other != nil && a == b && msg![env; this isSubsetOfSet:other]
}

- (bool)isEqual:(id)other {
    let class = env.objc.get_known_class("NSSet", &mut env.mem);
    this == other || (msg![env; other isKindOfClass:class] && msg![env; this isEqualToSet:other])
}

- (NSUInteger)hash {
    msg![env; this count]
}

@end

@implementation _touchHLE_NSSet: NSSet

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<SetHostObject>::default(), &mut env.mem)
}

@end

@implementation NSMutableSet: NSSet

+ (id)allocWithZone:(NSZonePtr)zone {
    msg_class![env; _touchHLE_NSMutableSet allocWithZone:zone]
}

+ (id)setWithCapacity:(NSUInteger)capacity {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithCapacity:capacity];
    autorelease(env, new)
}

- (id)initWithCapacity:(NSUInteger)_capacity {
    msg![env; this init]
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let new: id = msg_class![env; NSSet alloc];
    msg![env; new initWithSet:this]
}

- (())addObject:(id)object {
    insert(env, this, object, 1);
}

- (())addObjectsFromArray:(id)array {
    add_array(env, this, array);
}

- (())removeObject:(id)object {
    let mut dict = std::mem::take(&mut env.objc.borrow_mut::<SetHostObject>(this).dict);
    dict.remove(env, object);
    env.objc.borrow_mut::<SetHostObject>(this).dict = dict;
}

- (())removeAllObjects {
    std::mem::take(&mut env.objc.borrow_mut::<SetHostObject>(this).dict).release(env);
}

- (())unionSet:(id)other {
    if this == other { return; }
    let enumerator: id = msg![env; other objectEnumerator];
    loop {
        let next: id = msg![env; enumerator nextObject];
        if next == nil { break; }
        () = msg![env; this addObject:next];
    }
}

- (())minusSet:(id)other {
    if this == other {
        () = msg![env; this removeAllObjects];
        return;
    }
    let enumerator: id = msg![env; other objectEnumerator];
    loop {
        let next: id = msg![env; enumerator nextObject];
        if next == nil { break; }
        () = msg![env; this removeObject:next];
    }
}

- (())intersectSet:(id)other {
    for object in keys(env, this) {
        let keep: bool = msg![env; other containsObject:object];
        if !keep {
            () = msg![env; this removeObject:object];
        }
    }
}

- (())setSet:(id)other {
    if this != other {
        () = msg![env; this removeAllObjects];
        () = msg![env; this unionSet:other];
    }
}

@end

@implementation _touchHLE_NSMutableSet: NSMutableSet

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<SetHostObject>::default(), &mut env.mem)
}

@end

@implementation NSCountedSet: NSMutableSet

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host = Box::new(SetHostObject { counted: true, ..Default::default() });
    env.objc.alloc_object(this, host, &mut env.mem)
}

- (NSUInteger)countForObject:(id)object {
    let Some((_, value)) = member(env, this, object) else { return 0; };
    msg![env; value unsignedIntValue]
}

- (())removeObject:(id)object {
    let count: NSUInteger = msg![env; this countForObject:object];
    if count == 0 { return; }
    let mut dict = std::mem::take(&mut env.objc.borrow_mut::<SetHostObject>(this).dict);
    if count == 1 {
        dict.remove(env, object);
    } else {
        let value: id = msg_class![env; NSNumber numberWithUnsignedInt:(count - 1)];
        dict.insert(env, object, value, false);
    }
    env.objc.borrow_mut::<SetHostObject>(this).dict = dict;
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let new: id = msg_class![env; NSCountedSet alloc];
    msg![env; new initWithSet:this]
}

- (id)mutableCopyWithZone:(NSZonePtr)zone {
    msg![env; this copyWithZone:zone]
}

@end

};
