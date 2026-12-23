/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSInvocation`.

use super::ns_method_signature::{scalar_size, unqualified};
use crate::abi::{extend_stack_for_args, read_next_arg, write_next_arg, GuestArg};
use crate::cpu::Cpu;
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::libc::string::strdup;
use crate::mem::{ConstPtr, ConstVoidPtr, MutVoidPtr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, objc_msgSend, release, retain,
    ClassExports, HostObject, SEL,
};
use crate::Environment;

/// A scalar or pointer on the guest's 32-bit, soft-float ABI. Unset arguments
/// have zeroed storage, including optional object and error-out parameters.
#[derive(Clone, Copy)]
struct Slot {
    kind: u8,
    value: u64,
}

impl Slot {
    fn new(encoding: &[u8]) -> Self {
        let kind = unqualified(encoding).first().copied().unwrap_or(0);
        Self { kind, value: 0 }
    }

    fn size(self) -> usize {
        scalar_size(self.kind)
            .unwrap_or_else(|| unimplemented!("NSInvocation type {}", self.kind as char))
            as usize
    }

    fn read(&mut self, env: &Environment, ptr: ConstVoidPtr) {
        let mut bytes = [0; 8];
        let size = self.size();
        if size != 0 {
            bytes[..size].copy_from_slice(env.mem.bytes_at(ptr.cast(), size as u32));
        }
        self.value = u64::from_le_bytes(bytes);
    }

    fn write(self, env: &mut Environment, ptr: MutVoidPtr) {
        let size = self.size();
        if size != 0 {
            env.mem
                .bytes_at_mut(ptr.cast(), size as u32)
                .copy_from_slice(&self.value.to_le_bytes()[..size]);
        }
    }

    fn object(self) -> id {
        id::from_bits(self.value as u32)
    }

    fn retain(&mut self, env: &mut Environment) {
        match self.kind {
            b'@' => {
                retain(env, self.object());
            }
            b'*' if self.value != 0 => {
                self.value = strdup(env, ConstPtr::from_bits(self.value as u32)).to_bits() as u64;
            }
            _ => {}
        }
    }

    fn release(self, env: &mut Environment) {
        match self.kind {
            b'@' => release(env, self.object()),
            b'*' if self.value != 0 => env.mem.free(MutVoidPtr::from_bits(self.value as u32)),
            _ => {}
        }
    }

    fn low_word(self) -> u32 {
        match self.kind {
            b'c' => self.value as i8 as u32,
            b's' => self.value as i16 as u32,
            b'C' | b'B' => self.value as u8 as u32,
            b'S' => self.value as u16 as u32,
            _ => self.value as u32,
        }
    }
}

struct NSInvocationHostObject {
    sig: id,
    // Slots 0 and 1 are the target and selector.
    args: Vec<Slot>,
    result: Slot,
    retained: bool,
}
impl HostObject for NSInvocationHostObject {}

/// Acquire the replacement before dropping the old value, even for a C string
/// that points into the invocation's own storage.
fn replace(env: &mut Environment, this: id, index: Option<usize>, mut slot: Slot) {
    let retained = env.objc.borrow::<NSInvocationHostObject>(this).retained;
    if retained {
        slot.retain(env);
    }
    let state = env.objc.borrow_mut::<NSInvocationHostObject>(this);
    let dest = match index {
        Some(i) => &mut state.args[i],
        None => &mut state.result,
    };
    let previous = std::mem::replace(dest, slot);
    if retained {
        previous.release(env);
    }
}

/// Handle an ordinary message missed by method lookup. Signature lookup and
/// forwarding are themselves guest calls, so preserve the incoming ARM frame
/// before either can replace its argument registers.
pub(crate) fn try_forward(env: &mut Environment, receiver: id, selector: SEL) -> bool {
    let regs = *env.cpu.regs();
    let mut cmd = [0];
    selector.to_regs(&mut cmd);
    // A struct return uses a hidden first argument. Do not interpret it as id.
    if regs[0] != receiver.to_bits() || regs[1] != cmd[0] {
        return false;
    }
    if env
        .objc
        .object_has_method_named(&env.mem, receiver, "forwardingTargetForSelector:")
    {
        let target: id = msg![env; receiver forwardingTargetForSelector:selector];
        env.cpu.regs_mut().copy_from_slice(&regs);
        if target != nil
            && target != receiver
            && env.objc.object_has_method(&env.mem, target, selector)
        {
            env.cpu.regs_mut()[0] = target.to_bits();
            objc_msgSend(env, target, selector);
            return true;
        }
    }
    if !env
        .objc
        .object_has_method_named(&env.mem, receiver, "forwardInvocation:")
        || !env
            .objc
            .object_has_method_named(&env.mem, receiver, "methodSignatureForSelector:")
    {
        return false;
    }
    let sig: id = msg![env; receiver methodSignatureForSelector:selector];
    if sig == nil {
        env.cpu.regs_mut().copy_from_slice(&regs);
        return false;
    }

    let invocation: id = msg_class![env; NSInvocation invocationWithMethodSignature:sig];
    if invocation == nil {
        env.cpu.regs_mut().copy_from_slice(&regs);
        return false;
    }
    let state = env.objc.borrow_mut::<NSInvocationHostObject>(invocation);
    let sp = ConstPtr::from_bits(regs[Cpu::SP]);
    let mut word = 0;
    for slot in &mut state.args {
        let Some(size) = scalar_size(slot.kind) else {
            env.cpu.regs_mut().copy_from_slice(&regs);
            return false;
        };
        slot.value = if size > 4 {
            read_next_arg::<u64>(&mut word, &regs, sp, &env.mem)
        } else {
            read_next_arg::<u32>(&mut word, &regs, sp, &env.mem) as u64
        };
    }
    let Some(return_size) = scalar_size(state.result.kind) else {
        env.cpu.regs_mut().copy_from_slice(&regs);
        return false;
    };
    () = msg![env; receiver forwardInvocation:invocation];
    let result = env.objc.borrow::<NSInvocationHostObject>(invocation).result;
    let out = env.cpu.regs_mut();
    out.copy_from_slice(&regs);
    if return_size > 0 {
        out[0] = result.low_word();
    }
    if return_size > 4 {
        out[1] = (result.value >> 32) as u32;
    }
    true
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSInvocation: NSObject

+ (id)invocationWithMethodSignature:(id)sig {
    let count: NSUInteger = msg![env; sig numberOfArguments];
    if count < 2 { return crate::objc::nil; }
    let mut args = Vec::with_capacity(count as usize);
    for i in 0..count {
        let ty: ConstPtr<u8> = msg![env; sig getArgumentTypeAtIndex:i];
        args.push(Slot::new(env.mem.cstr_at(ty)));
    }
    let ty: ConstPtr<u8> = msg![env; sig methodReturnType];
    let result = Slot::new(env.mem.cstr_at(ty));
    retain(env, sig);
    let state = Box::new(NSInvocationHostObject { sig, args, result, retained: false });
    let invocation = env.objc.alloc_object(this, state, &mut env.mem);
    autorelease(env, invocation)
}

- (id)methodSignature {
    env.objc.borrow::<NSInvocationHostObject>(this).sig
}
- (id)target {
    env.objc.borrow::<NSInvocationHostObject>(this).args[0].object()
}
- (())setTarget:(id)target {
    let mut slot = env.objc.borrow::<NSInvocationHostObject>(this).args[0];
    slot.value = target.to_bits() as u64;
    replace(env, this, Some(0), slot);
}
- (SEL)selector {
    let slot = env.objc.borrow::<NSInvocationHostObject>(this).args[1];
    <SEL as GuestArg>::from_regs(&[slot.low_word()])
}
- (())setSelector:(SEL)selector {
    let mut word = [0];
    selector.to_regs(&mut word);
    env.objc.borrow_mut::<NSInvocationHostObject>(this).args[1].value = word[0] as u64;
}

- (bool)argumentsRetained {
    env.objc.borrow::<NSInvocationHostObject>(this).retained
}
- (())retainArguments {
    let state = env.objc.borrow::<NSInvocationHostObject>(this);
    if state.retained { return; }
    let mut args = state.args.clone();
    let mut result = state.result;
    for slot in &mut args { slot.retain(env); }
    result.retain(env);
    let state = env.objc.borrow_mut::<NSInvocationHostObject>(this);
    state.args = args;
    state.result = result;
    state.retained = true;
}

- (())setArgument:(ConstVoidPtr)ptr atIndex:(NSInteger)index {
    let mut slot = env.objc.borrow::<NSInvocationHostObject>(this).args[index as usize];
    slot.read(env, ptr);
    replace(env, this, Some(index as usize), slot);
}
- (())getArgument:(MutVoidPtr)ptr atIndex:(NSInteger)index {
    let slot = env.objc.borrow::<NSInvocationHostObject>(this).args[index as usize];
    slot.write(env, ptr);
}
- (())setReturnValue:(ConstVoidPtr)ptr {
    let mut slot = env.objc.borrow::<NSInvocationHostObject>(this).result;
    slot.read(env, ptr);
    replace(env, this, None, slot);
}
- (())getReturnValue:(MutVoidPtr)ptr {
    let slot = env.objc.borrow::<NSInvocationHostObject>(this).result;
    slot.write(env, ptr);
}

- (())invokeWithTarget:(id)target {
    () = msg![env; this setTarget:target];
    () = msg![env; this invoke];
}

- (())invoke {
    let state = env.objc.borrow::<NSInvocationHostObject>(this);
    let mut result = state.result;
    let result_size = result.size();
    let args = state.args.clone();
    let target = args[0].object();
    let selector = <SEL as GuestArg>::from_regs(&[args[1].low_word()]);
    let words = args.iter().map(|arg| arg.size().div_ceil(4)).sum();
    let old_sp = extend_stack_for_args(words, env.cpu.regs_mut());
    let mut pos = 0;
    for slot in args {
        write_next_arg(&mut pos, env.cpu.regs_mut(), &mut env.mem, slot.low_word());
        if slot.size() == 8 {
            write_next_arg(&mut pos, env.cpu.regs_mut(), &mut env.mem, (slot.value >> 32) as u32);
        }
    }
    objc_msgSend(env, target, selector);
    let regs = env.cpu.regs_mut();
    regs[Cpu::SP] = old_sp;
    if result_size != 0 {
        result.value = regs[0] as u64;
        if result_size == 8 { result.value |= (regs[1] as u64) << 32; }
        replace(env, this, None, result);
    }
}

- (())dealloc {
    let state = env.objc.borrow_mut::<NSInvocationHostObject>(this);
    let (sig, retained, args, result) = (state.sig, state.retained, std::mem::take(&mut state.args), state.result);
    if retained {
        for arg in args { arg.release(env); }
        result.release(env);
    }
    release(env, sig);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};
