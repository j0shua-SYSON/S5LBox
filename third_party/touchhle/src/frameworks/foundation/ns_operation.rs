/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Foundation operations on emulated threads. Each worker has an autorelease
//! pool per job. Main-queue jobs are delivered through the main run loop.

use super::{ns_array, ns_run_loop, ns_thread, NSInteger, NSUInteger};
use crate::objc::{
    autorelease, id, msg, msg_class, msg_send_no_type_checking, msg_super, nil, objc_classes,
    release, retain, ClassExports, HostObject, NSZonePtr, SEL,
};
use crate::Environment;
use std::time::Duration;

#[derive(Default)]
struct Operation {
    cancelled: bool,
    executing: bool,
    finished: bool,
    enqueued: bool,
    priority: NSInteger,
    dependencies: Vec<id>,
    // NSInvocationOperation
    target: id,
    selector: Option<SEL>,
    argument: id,
    result: id,
}
impl HostObject for Operation {}

#[derive(Default)]
struct Queue {
    main: bool,
    suspended: bool,
    name: id,
    limit: NSInteger,
    pending: Vec<id>,
    running: Vec<id>,
    workers: usize,
}
impl HostObject for Queue {}

impl Queue {
    fn parallelism(&self) -> usize {
        if self.main {
            1
        }
        // Guest workers share a CPU. Bound stack allocations even when a
        // caller requests unlimited parallelism.
        else if self.limit < 1 {
            2
        } else {
            (self.limit as usize).min(8)
        }
    }
}

fn retained_snapshot(env: &mut Environment, items: Vec<id>) -> Vec<id> {
    for &item in &items {
        retain(env, item);
    }
    items
}

fn queue_items(env: &mut Environment, queue: id) -> Vec<id> {
    let state = env.objc.borrow::<Queue>(queue);
    let items = state
        .running
        .iter()
        .chain(&state.pending)
        .copied()
        .collect();
    retained_snapshot(env, items)
}

fn enqueue(env: &mut Environment, queue: id, operation: id) {
    if operation == nil {
        return;
    }
    let op = env.objc.borrow_mut::<Operation>(operation);
    if op.enqueued || op.finished || op.executing {
        return;
    }
    op.enqueued = true;
    retain(env, operation);
    env.objc.borrow_mut::<Queue>(queue).pending.push(operation);
}

fn schedule(env: &mut Environment, queue: id) {
    let state = env.objc.borrow_mut::<Queue>(queue);
    if state.suspended || state.pending.is_empty() {
        return;
    }
    let desired = state
        .parallelism()
        .min(state.pending.len() + state.running.len());
    let additional = desired.saturating_sub(state.workers);
    state.workers += additional;
    let main = state.main;
    if additional == 0 {
        return;
    }
    let selector = env
        .objc
        .register_host_selector("_touchHLEProcessQueue:".into(), &mut env.mem);
    if main {
        () = msg![env; queue performSelectorOnMainThread:selector withObject:nil waitUntilDone:false];
    } else {
        for _ in 0..additional {
            ns_thread::detach_new_thread_inner(env, selector, queue, nil, false);
        }
    }
}

// isReady and queuePriority can run guest code. Keep the snapshot alive,
// and take a job only if another worker hasn't claimed it in the meantime.
fn take_ready(env: &mut Environment, queue: id) -> Option<id> {
    let items = env.objc.borrow::<Queue>(queue).pending.clone();
    let items = retained_snapshot(env, items);
    let mut candidates = Vec::new();
    for &item in &items {
        let ready: bool = msg![env; item isReady];
        if ready {
            let priority: NSInteger = msg![env; item queuePriority];
            candidates.push((priority, item));
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    let state = env.objc.borrow_mut::<Queue>(queue);
    let job = if state.suspended || state.running.len() >= state.parallelism() {
        None
    } else {
        candidates.into_iter().find_map(|(_, item)| {
            let index = state.pending.iter().position(|&other| other == item)?;
            state.pending.remove(index);
            state.running.push(item);
            Some(item)
        })
    };
    for item in items {
        release(env, item);
    }
    job
}

fn start_job(env: &mut Environment, queue: id, job: id) {
    let previous = std::mem::replace(
        &mut env
            .get_tl_framework_state()
            .foundation
            .current_operation_queue,
        queue,
    );
    () = msg![env; job start];
    env.get_tl_framework_state()
        .foundation
        .current_operation_queue = previous;
}

fn finish_job(env: &mut Environment, queue: id, job: id) {
    env.objc
        .borrow_mut::<Queue>(queue)
        .running
        .retain(|&item| item != job);
    env.objc.borrow_mut::<Operation>(job).enqueued = false;
    release(env, job);
}

// An asynchronous job may depend on a timer or another main-thread callback
// to finish. Keep the main queue's worker slot reserved and yield to UIKit.
fn revisit_main_queue(env: &mut Environment, queue: id) {
    let selector = env
        .objc
        .register_host_selector("_touchHLEProcessQueue:".into(), &mut env.mem);
    () = msg![env; queue performSelector:selector withObject:nil afterDelay:0.005f64];
}

fn process(env: &mut Environment, queue: id) {
    let main = env.objc.borrow::<Queue>(queue).main;
    if main {
        let previous = env.objc.borrow::<Queue>(queue).running.first().copied();
        if let Some(job) = previous {
            if !msg![env; job isFinished] {
                return revisit_main_queue(env, queue);
            }
            finish_job(env, queue, job);
        }
    }
    loop {
        let state = env.objc.borrow::<Queue>(queue);
        if state.suspended || state.pending.is_empty() || state.workers > state.parallelism() {
            break;
        }
        let pool: id = msg_class![env; NSAutoreleasePool new];
        let job = take_ready(env, queue);
        if let Some(job) = job {
            start_job(env, queue, job);
            while !msg![env; job isFinished] {
                if main {
                    () = msg![env; pool drain];
                    return revisit_main_queue(env, queue);
                }
                let run_loop: id = msg_class![env; NSRunLoop currentRunLoop];
                ns_run_loop::run_run_loop_single_iteration(env, run_loop);
            }
            finish_job(env, queue, job);
        }
        () = msg![env; pool drain];
        if main {
            if job.is_none() {
                return revisit_main_queue(env, queue);
            }
            // Give timers and display events an opportunity between jobs.
            break;
        }
        if job.is_none() {
            env.sleep(Duration::from_millis(5));
        }
    }
    env.objc.borrow_mut::<Queue>(queue).workers -= 1;
    schedule(env, queue);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation NSOperation: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Operation>::default(), &mut env.mem)
}
- (bool)isConcurrent { false }
- (bool)isAsynchronous { msg![env; this isConcurrent] }
- (bool)isExecuting { env.objc.borrow::<Operation>(this).executing }
- (bool)isFinished { env.objc.borrow::<Operation>(this).finished }
- (bool)isCancelled { env.objc.borrow::<Operation>(this).cancelled }
- (())cancel {
    let op = env.objc.borrow_mut::<Operation>(this);
    if !op.finished { op.cancelled = true; }
}
- (bool)isReady {
    let op = env.objc.borrow::<Operation>(this);
    if op.cancelled { return true; }
    let items = op.dependencies.clone();
    let items = retained_snapshot(env, items);
    let ready = items.iter().all(|&item| msg![env; item isFinished]);
    for item in items { release(env, item); }
    ready
}
- (())addDependency:(id)item {
    if item == nil || item == this { return; }
    let dependencies = &mut env.objc.borrow_mut::<Operation>(this).dependencies;
    if !dependencies.contains(&item) {
        dependencies.push(item);
        retain(env, item);
    }
}
- (())removeDependency:(id)item {
    let dependencies = &mut env.objc.borrow_mut::<Operation>(this).dependencies;
    if let Some(index) = dependencies.iter().position(|&other| other == item) {
        dependencies.remove(index);
        release(env, item);
    }
}
- (id)dependencies {
    let items = env.objc.borrow::<Operation>(this).dependencies.clone();
    let items = retained_snapshot(env, items);
    let array = ns_array::from_vec(env, items);
    autorelease(env, array)
}
- (NSInteger)queuePriority { env.objc.borrow::<Operation>(this).priority }
- (())setQueuePriority:(NSInteger)priority {
    let priority = match priority {
        ..=-8 => -8, -7..=-4 => -4, -3..=3 => 0, 4..=7 => 4, _ => 8,
    };
    env.objc.borrow_mut::<Operation>(this).priority = priority;
}
- (())start {
    let op = env.objc.borrow_mut::<Operation>(this);
    if op.executing || op.finished { return; }
    if !op.cancelled {
        op.executing = true;
        () = msg![env; this main];
    }
    let op = env.objc.borrow_mut::<Operation>(this);
    op.executing = false;
    op.finished = true;
}
- (())main {}
- (())waitUntilFinished {
    while !msg![env; this isFinished] { env.sleep(Duration::from_millis(2)); }
}
- (())dealloc {
    let state = std::mem::take(env.objc.borrow_mut::<Operation>(this));
    for object in state.dependencies.into_iter().chain([state.target, state.argument, state.result]) {
        release(env, object);
    }
    () = msg_super![env; this dealloc];
}
@end

@implementation NSInvocationOperation: NSOperation
- (id)initWithTarget:(id)target selector:(SEL)selector object:(id)argument {
    let this: id = msg_super![env; this init];
    if target == nil || selector.is_null() {
        release(env, this);
        return nil;
    }
    retain(env, target);
    retain(env, argument);
    let op = env.objc.borrow_mut::<Operation>(this);
    op.target = target;
    op.selector = Some(selector);
    op.argument = argument;
    this
}
- (())main {
    let op = env.objc.borrow::<Operation>(this);
    let (target, selector, arg) = (op.target, op.selector.unwrap(), op.argument);
    let returns_object = env.objc.object_get_method_signature(&env.mem, target, selector)
        .copied().filter(|p| !p.is_null()).is_some_and(|p| matches!(env.mem.read(p), b'@' | b'#'));
    // Guest methods returning void can leave arbitrary bits in r0.
    let result: id = if selector.as_str(&env.mem).ends_with(':') {
        msg_send_no_type_checking(env, (target, selector, arg))
    } else {
        msg_send_no_type_checking(env, (target, selector))
    };
    if returns_object {
        retain(env, result);
        let old = std::mem::replace(&mut env.objc.borrow_mut::<Operation>(this).result, result);
        release(env, old);
    }
}
- (id)result { env.objc.borrow::<Operation>(this).result }
@end

@implementation NSOperationQueue: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    let queue = Queue { limit: -1, ..Default::default() };
    env.objc.alloc_object(this, Box::new(queue), &mut env.mem)
}
+ (id)mainQueue {
    let main = env.framework_state.foundation.main_operation_queue;
    if main != nil { return main; }
    let queue: id = msg_class![env; NSOperationQueue new];
    let state = env.objc.borrow_mut::<Queue>(queue);
    state.main = true;
    state.limit = 1;
    env.framework_state.foundation.main_operation_queue = queue;
    queue
}
+ (id)currentQueue {
    let queue = env.get_tl_framework_state().foundation.current_operation_queue;
    if queue == nil && env.current_thread == 0 {
        msg![env; this mainQueue]
    } else { queue }
}
- (id)name { env.objc.borrow::<Queue>(this).name }
- (())setName:(id)value {
    let copy: id = msg![env; value copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Queue>(this).name, copy);
    release(env, old);
}
- (NSInteger)maxConcurrentOperationCount { env.objc.borrow::<Queue>(this).limit }
- (())setMaxConcurrentOperationCount:(NSInteger)limit {
    let queue = env.objc.borrow_mut::<Queue>(this);
    if !queue.main && (limit == -1 || limit > 0) { queue.limit = limit; }
    schedule(env, this);
}
- (bool)isSuspended { env.objc.borrow::<Queue>(this).suspended }
- (())setSuspended:(bool)value {
    env.objc.borrow_mut::<Queue>(this).suspended = value;
    if !value { schedule(env, this); }
}
- (NSUInteger)operationCount {
    let queue = env.objc.borrow::<Queue>(this);
    (queue.pending.len() + queue.running.len()) as NSUInteger
}
- (id)operations {
    let items = queue_items(env, this);
    let array = ns_array::from_vec(env, items);
    autorelease(env, array)
}
- (())addOperation:(id)operation {
    enqueue(env, this, operation);
    schedule(env, this);
}
- (())addOperations:(id)operations waitUntilFinished:(bool)wait {
    let count: NSUInteger = msg![env; operations count];
    let mut jobs = Vec::new();
    for index in 0..count {
        let operation: id = msg![env; operations objectAtIndex:index];
        enqueue(env, this, operation);
        if wait { jobs.push(retain(env, operation)); }
    }
    schedule(env, this);
    for job in jobs {
        () = msg![env; job waitUntilFinished];
        release(env, job);
    }
}
- (())cancelAllOperations {
    for operation in queue_items(env, this) {
        () = msg![env; operation cancel];
        release(env, operation);
    }
}
- (())waitUntilAllOperationsAreFinished {
    loop {
        let count: NSUInteger = msg![env; this operationCount];
        if count == 0 { break; }
        env.sleep(Duration::from_millis(2));
    }
}
- (())_touchHLEProcessQueue:(id)_unused { process(env, this); }
- (())dealloc {
    let queue = std::mem::take(env.objc.borrow_mut::<Queue>(this));
    for operation in queue.pending.into_iter().chain(queue.running) {
        env.objc.borrow_mut::<Operation>(operation).enqueued = false;
        release(env, operation);
    }
    release(env, queue.name);
    () = msg_super![env; this dealloc];
}
@end
};
