/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::dyld::{export_c_func, FunctionExports};
use crate::environment::ThreadId;
use crate::libc::errno::{set_errno, EINVAL, ENOMEM};
use crate::mem::{ConstPtr, ConstVoidPtr, MutPtr, MutVoidPtr, Ptr, SafeRead};
use crate::Environment;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct State {
    stacks: HashMap<ThreadId, SignalStack>,
}

// 32-bit Darwin stack_t. The addresses are guest pointers, never host stacks.
#[repr(C)]
#[derive(Clone, Copy)]
struct SignalStack {
    base: MutVoidPtr,
    size: u32,
    flags: i32,
}
unsafe impl SafeRead for SignalStack {}

const SS_DISABLE: i32 = 4;
const MINSIGSTKSZ: u32 = 32768;

// Registration and queries are per guest thread. Signal delivery, including
// dispatch on a registered alternate stack, is still unimplemented.
fn sigaltstack(env: &mut Environment, new: ConstPtr<SignalStack>, old: MutPtr<SignalStack>) -> i32 {
    let requested = (!new.is_null()).then(|| env.mem.read(new));
    let thread = env.current_thread;
    let stacks = &mut env.libc_state.signal.stacks;
    if !old.is_null() {
        let previous = stacks.get(&thread).copied().unwrap_or(SignalStack {
            base: Ptr::null(),
            size: 0,
            flags: SS_DISABLE,
        });
        env.mem.write(old, previous);
    }
    if let Some(stack) = requested {
        match stack.flags {
            SS_DISABLE => {
                stacks.remove(&thread);
            }
            0 if stack.size >= MINSIGSTKSZ => {
                stacks.insert(thread, stack);
            }
            flags => {
                set_errno(env, if flags == 0 { ENOMEM } else { EINVAL });
                return -1;
            }
        }
    }
    0
}

fn sigaction(env: &mut Environment, signum: i32, act: ConstVoidPtr, old_act: MutVoidPtr) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    log!("TODO: sigaction({:?}, {:?}, {:?})", signum, act, old_act);
    0
}

fn signal(env: &mut Environment, signum: i32, handler: MutVoidPtr) -> MutVoidPtr {
    // TODO: handle errno properly
    set_errno(env, 0);

    log!("TODO: signal({:?}, {:?})", signum, handler);
    Ptr::null()
}

fn sigprocmask(env: &mut Environment, how: i32, set: ConstVoidPtr, old_set: MutVoidPtr) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    log!("TODO: sigprocmask({}, {:?}, {:?})", how, set, old_set);
    0
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(sigaltstack(_, _)),
    export_c_func!(sigaction(_, _, _)),
    export_c_func!(signal(_, _)),
    export_c_func!(sigprocmask(_, _, _)),
];
