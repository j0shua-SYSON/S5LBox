/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `setjmp.h`.
//!
//! Note that `setjmp` and `longjmp` are defined as macros in the C standard,
//! but it seems like the implementation of these on iPhone OS uses real
//! functions.

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, SafeRead};
use crate::{abi, Environment};

// Below apps are Fuse powered ones, this engine is using setjmp/longjmp for
// a custom "fibers" implementation. It _does not_ jump across host stack
// frames, but we do not have a good way to detect that right now.
// Thus, those are exempted from the check.
// You need to have a good reason to extend this list!
const ALLOWED_FOR_LONGJMP_BYPASS: [&str; 5] = [
    "com.activision.CBNK2",
    "com.ea.fifa10.bv",
    "com.ea.fifa10inc",
    "com.ea.fifa10wc.bv",
    "com.ea.fifa10wc.inc",
];

#[repr(C)]
#[derive(Debug)]
struct JmpBuf {
    r4: u32,
    r5: u32,
    r6: u32,
    fp: u32,
    r8: u32,
    r10: u32,
    r11: u32,
    sp: u32,
    lr: u32,
    signal_mask: u32,
    s16_to_s31: [u32; 16],
    reserved: [u32; 2],
}

unsafe impl SafeRead for JmpBuf {}

fn setjmp(env: &mut Environment, jmp_buf: MutPtr<JmpBuf>) -> i32 {
    let regs = env.cpu.regs();
    let lr = regs[crate::cpu::Cpu::LR];
    log_dbg!("setjmp() at {:#x}", lr);
    let buf = JmpBuf {
        r4: regs[4],
        r5: regs[5],
        r6: regs[6],
        fp: regs[abi::FRAME_POINTER],
        r8: regs[8],
        r10: regs[10],
        r11: regs[11],
        sp: regs[crate::cpu::Cpu::SP],
        lr,
        signal_mask: env.threads[env.current_thread].signal_mask,
        s16_to_s31: env.cpu.saved_vfp_registers(),
        reserved: [0; 2],
    };
    env.mem.write(jmp_buf, buf);
    0 // no longjmp() was performed
}

fn resume(env: &mut Environment, jmp_buf: MutPtr<JmpBuf>, status: u32, restore_mask: bool) {
    let lr = env.cpu.regs()[crate::cpu::Cpu::LR];
    let fp = env.cpu.regs()[abi::FRAME_POINTER];

    let buf = env.mem.read(jmp_buf);
    let cur_stack = env.stack_for_longjmp(lr, fp);
    let other_stack = env.stack_for_longjmp(buf.lr, buf.fp);
    if cur_stack.last() != other_stack.last()
        && !ALLOWED_FOR_LONGJMP_BYPASS.contains(&env.bundle.bundle_identifier())
    {
        panic!("longjmp across host stack frames, current {cur_stack:?}, other {other_stack:?}");
    }
    if restore_mask {
        super::signal::restore_mask(env, buf.signal_mask);
    }
    env.cpu.restore_vfp_registers(buf.s16_to_s31);
    let regs = env.cpu.regs_mut();
    regs[0] = if status == 0 { 1 } else { status };
    regs[4] = buf.r4;
    regs[5] = buf.r5;
    regs[6] = buf.r6;
    regs[abi::FRAME_POINTER] = buf.fp;
    regs[8] = buf.r8;
    regs[10] = buf.r10;
    regs[11] = buf.r11;
    regs[crate::cpu::Cpu::SP] = buf.sp;
    regs[crate::cpu::Cpu::LR] = buf.lr;
    env.cpu
        .branch(GuestFunction::from_addr_with_thumb_bit(buf.lr));
}

// In the guest ARM ABI, sigjmp_buf has one extra word after jmp_buf.
// Keeping the flag in guest memory lets an app copy the entire context.
fn sigsetjmp(env: &mut Environment, buffer: MutPtr<JmpBuf>, save_mask: i32) -> i32 {
    env.mem.write(buffer.cast::<i32>() + 28, save_mask);
    setjmp(env, buffer)
}

fn siglongjmp(env: &mut Environment, buffer: MutPtr<JmpBuf>, status: u32) {
    let restore_mask = env.mem.read(buffer.cast::<i32>() + 28) != 0;
    resume(env, buffer, status, restore_mask);
}

fn longjmp(env: &mut Environment, buffer: MutPtr<JmpBuf>, status: u32) {
    resume(env, buffer, status, true)
}

fn _longjmp(env: &mut Environment, buffer: MutPtr<JmpBuf>, status: u32) {
    resume(env, buffer, status, false)
}

fn _setjmp(env: &mut Environment, buffer: MutPtr<JmpBuf>) -> i32 {
    setjmp(env, buffer)
}

#[test]
fn guest_jump_buffer_has_the_expected_word_count() {
    assert_eq!(std::mem::size_of::<JmpBuf>(), 28 * 4);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(setjmp(_)),
    export_c_func!(longjmp(_, _)),
    export_c_func!(_setjmp(_)),
    export_c_func!(_longjmp(_, _)),
    export_c_func!(sigsetjmp(_, _)),
    export_c_func!(siglongjmp(_, _)),
];
