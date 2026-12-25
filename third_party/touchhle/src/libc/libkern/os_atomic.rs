/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `libkern/OSAtomic.h`
//!
//! Atomic operations.
//!
//! Right now touchHLE is a single host thread application.
//! Thus, the execution of host functions couldn't be interrupted
//! by other threads. So we consider host functions to be atomic!

use crate::dyld::FunctionExports;
use crate::mem::{MutPtr, MutVoidPtr};
use crate::Environment;
use crate::{export_c_func, export_c_func_aliased};

fn OSAtomicAdd32(env: &mut Environment, amount: i32, value_ptr: MutPtr<i32>) -> i32 {
    OSAtomicAdd32Barrier(env, amount, value_ptr)
}

fn OSAtomicAdd32Barrier(env: &mut Environment, the_amount: i32, the_value: MutPtr<i32>) -> i32 {
    let curr = env.mem.read(the_value);
    let new = curr.wrapping_add(the_amount);
    env.mem.write(the_value, new);
    new
}

fn OSAtomicOr32(env: &mut Environment, mask: u32, value: MutPtr<u32>) -> i32 {
    let result = env.mem.read(value) | mask;
    env.mem.write(value, result);
    result as i32
}

fn OSAtomicAnd32(env: &mut Environment, mask: u32, value: MutPtr<u32>) -> i32 {
    let result = env.mem.read(value) & mask;
    env.mem.write(value, result);
    result as i32
}

fn OSAtomicXor32(env: &mut Environment, mask: u32, value: MutPtr<u32>) -> i32 {
    let result = env.mem.read(value) ^ mask;
    env.mem.write(value, result);
    result as i32
}

// These routines number bits from the high bit of the first byte. Operating
// on that byte also allows an unaligned base and preserves neighboring bits.
fn OSAtomicTestAndSet(env: &mut Environment, bit: u32, base: MutPtr<u8>) -> bool {
    let address = base + (bit >> 3);
    let mask = 0x80u8 >> (bit & 7);
    let old = env.mem.read(address);
    env.mem.write(address, old | mask);
    old & mask != 0
}

fn OSAtomicTestAndClear(env: &mut Environment, bit: u32, base: MutPtr<u8>) -> bool {
    let address = base + (bit >> 3);
    let mask = 0x80u8 >> (bit & 7);
    let old = env.mem.read(address);
    env.mem.write(address, old & !mask);
    old & mask != 0
}

fn OSAtomicCompareAndSwap32(
    env: &mut Environment,
    old_value: i32,
    new_value: i32,
    the_value: MutPtr<i32>,
) -> bool {
    OSAtomicCompareAndSwap32Barrier(env, old_value, new_value, the_value)
}

fn OSAtomicCompareAndSwapIntBarrier(
    env: &mut Environment,
    old_value: i32,
    new_value: i32,
    the_value: MutPtr<i32>,
) -> bool {
    OSAtomicCompareAndSwap32Barrier(env, old_value, new_value, the_value)
}

fn OSAtomicCompareAndSwap32Barrier(
    env: &mut Environment,
    old_value: i32,
    new_value: i32,
    the_value: MutPtr<i32>,
) -> bool {
    if old_value == env.mem.read(the_value) {
        env.mem.write(the_value, new_value);
        true
    } else {
        false
    }
}

fn OSAtomicCompareAndSwapPtr(
    env: &mut Environment,
    old_value: MutVoidPtr,
    new_value: MutVoidPtr,
    the_value: MutPtr<MutVoidPtr>,
) -> bool {
    OSAtomicCompareAndSwapPtrBarrier(env, old_value, new_value, the_value)
}

fn OSAtomicCompareAndSwapPtrBarrier(
    env: &mut Environment,
    old_value: MutVoidPtr,
    new_value: MutVoidPtr,
    the_value: MutPtr<MutVoidPtr>,
) -> bool {
    if old_value == env.mem.read(the_value) {
        env.mem.write(the_value, new_value);
        true
    } else {
        false
    }
}

fn OSSpinLockTry(env: &mut Environment, lock: MutPtr<i32>) -> bool {
    OSAtomicCompareAndSwap32Barrier(env, 0, 1, lock)
}

fn OSSpinLockLock(env: &mut Environment, lock: MutPtr<i32>) {
    // All guest threads share this worker. Yield on contention so the
    // thread holding the lock gets a chance to run and release it.
    while !OSSpinLockTry(env, lock) {
        env.yield_thread(crate::environment::ThreadBlock::NotBlocked);
    }
}

fn OSSpinLockUnlock(env: &mut Environment, lock: MutPtr<i32>) {
    env.mem.write(lock, 0);
}

fn OSMemoryBarrier(_env: &mut Environment) {
    // no-op
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(OSAtomicOr32(_, _)),
    export_c_func_aliased!("OSAtomicOr32Barrier", OSAtomicOr32(_, _)),
    export_c_func!(OSAtomicAnd32(_, _)),
    export_c_func_aliased!("OSAtomicAnd32Barrier", OSAtomicAnd32(_, _)),
    export_c_func!(OSAtomicXor32(_, _)),
    export_c_func_aliased!("OSAtomicXor32Barrier", OSAtomicXor32(_, _)),
    export_c_func!(OSAtomicTestAndSet(_, _)),
    export_c_func_aliased!("OSAtomicTestAndSetBarrier", OSAtomicTestAndSet(_, _)),
    export_c_func!(OSAtomicTestAndClear(_, _)),
    export_c_func_aliased!("OSAtomicTestAndClearBarrier", OSAtomicTestAndClear(_, _)),
    export_c_func!(OSAtomicAdd32(_, _)),
    export_c_func!(OSAtomicAdd32Barrier(_, _)),
    export_c_func!(OSAtomicCompareAndSwap32(_, _, _)),
    export_c_func!(OSAtomicCompareAndSwapIntBarrier(_, _, _)),
    export_c_func!(OSAtomicCompareAndSwap32Barrier(_, _, _)),
    export_c_func!(OSAtomicCompareAndSwapPtr(_, _, _)),
    export_c_func!(OSAtomicCompareAndSwapPtrBarrier(_, _, _)),
    export_c_func!(OSSpinLockTry(_)),
    export_c_func!(OSSpinLockLock(_)),
    export_c_func!(OSSpinLockUnlock(_)),
    export_c_func!(OSMemoryBarrier()),
];
