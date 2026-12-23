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

// SIGKILL and SIGSTOP are never blocked. The mask is emulated state only.
const UNMASKABLE: u32 = (1 << (9 - 1)) | (1 << (17 - 1));

fn updated_mask(old: u32, how: i32, requested: u32) -> Option<u32> {
    let mask = match how {
        1 => old | requested,  // SIG_BLOCK
        2 => old & !requested, // SIG_UNBLOCK
        3 => requested,        // SIG_SETMASK
        _ => return None,
    };
    Some(mask & !UNMASKABLE)
}

pub(super) fn restore_mask(env: &mut Environment, mask: u32) {
    env.threads[env.current_thread].signal_mask = mask & !UNMASKABLE;
}

fn sigprocmask(env: &mut Environment, how: i32, set: ConstPtr<u32>, old_set: MutPtr<u32>) -> i32 {
    let previous = env.threads[env.current_thread].signal_mask;
    if !set.is_null() {
        let Some(next) = updated_mask(previous, how, env.mem.read(set)) else {
            set_errno(env, EINVAL);
            return -1;
        };
        restore_mask(env, next);
    }
    if !old_set.is_null() {
        env.mem.write(old_set, previous);
    }
    0
}

#[test]
fn updating_the_signal_mask_preserves_unrelated_bits() {
    assert_eq!(updated_mask(2, 1, 4 | UNMASKABLE), Some(6));
    assert_eq!(updated_mask(6, 2, 4), Some(2));
    assert_eq!(updated_mask(6, 3, 8), Some(8));
    assert_eq!(updated_mask(6, 0, 8), None);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(sigaltstack(_, _)),
    export_c_func!(sigaction(_, _, _)),
    export_c_func!(signal(_, _)),
    export_c_func!(sigprocmask(_, _, _)),
];
