/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSMethodSignature`.
//!
//! Resources:
//! - [Type encodings](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ObjCRuntimeGuide/Articles/ocrtTypeEncodings.html#//apple_ref/doc/uid/TP40008048-CH100)
//! - [Method signatures](https://gcc.gnu.org/onlinedocs/gcc-4.9.0/gcc/Method-signatures.html)

use crate::frameworks::foundation::NSUInteger;
use crate::mem::ConstPtr;
use crate::objc::{autorelease, id, method_types, nil, objc_classes, ClassExports, HostObject};
struct NSMethodSignatureHostObject {
    return_type: ConstPtr<u8>,
    arg_types: Vec<ConstPtr<u8>>,
}
impl HostObject for NSMethodSignatureHostObject {}

pub(super) fn unqualified(ty: &[u8]) -> &[u8] {
    &ty[ty.iter().take_while(|c| b"rnNoORV".contains(c)).count()..]
}

pub(super) fn scalar_size(kind: u8) -> Option<NSUInteger> {
    Some(match kind {
        b'v' => 0,
        b'c' | b'C' | b'B' => 1,
        b's' | b'S' => 2,
        b'@' | b'#' | b':' | b'^' | b'*' | b'i' | b'I' | b'l' | b'L' | b'f' => 4,
        b'q' | b'Q' | b'd' | b'D' => 8,
        _ => return None,
    })
}

/// Size and alignment on 32-bit Darwin ARM. Longs and pointers are 4 bytes,
/// and even double-width values have at most 4-byte alignment in aggregates.
pub(super) fn layout(ty: &[u8], depth: u8) -> Option<(u32, u32)> {
    if depth > 32 {
        return None;
    }
    let ty = unqualified(ty);
    let (&kind, rest) = ty.split_first()?;
    if let Some(size) = scalar_size(kind) {
        return Some((size, size.clamp(1, 4)));
    }
    match kind {
        b'[' => {
            let rest = rest.strip_suffix(b"]")?;
            let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
            let count = std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()?;
            let (size, alignment) = layout(&rest[digits..], depth + 1)?;
            Some((size.checked_mul(count)?, alignment))
        }
        b'{' | b'(' => {
            let mut fields = rest.get(rest.iter().position(|&c| c == b'=')? + 1..rest.len() - 1)?;
            let (mut total, mut alignment) = (0u32, 1);
            while !fields.is_empty() {
                if let Some(quoted) = fields.strip_prefix(b"\"") {
                    fields = &quoted[quoted.iter().position(|&c| c == b'"')? + 1..];
                }
                let field = method_types(fields).next()?;
                fields = &fields[field.len()..];
                let (size, align) = layout(field, depth + 1)?;
                alignment = alignment.max(align);
                total = if kind == b'{' {
                    total.checked_next_multiple_of(align)?.checked_add(size)?
                } else {
                    total.max(size)
                };
            }
            Some((total.checked_next_multiple_of(alignment)?, alignment))
        }
        _ => None,
    }
}

#[test]
fn guest_type_layout() {
    assert_eq!(layout(b"v", 0), Some((0, 1)));
    assert_eq!(layout(b"r^{Opaque=}", 0), Some((4, 4)));
    assert_eq!(layout(b"{CGRect={CGPoint=ff}{CGSize=ff}}", 0), Some((16, 4)));
    assert_eq!(layout(b"{Entry=\"tag\"c\"body\"[2d]s}", 0), Some((24, 4)));
    assert_eq!(layout(b"(Number=iq)", 0), Some((8, 4)));
    assert_eq!(layout(b"[4294967295d]", 0), None);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSMethodSignature: NSObject

+ (id)signatureWithObjCTypes:(ConstPtr<u8>)types {
    if types.is_null() { return nil; }
    let signature = env.mem.cstr_at(types).to_owned();
    let mut fields = method_types(&signature);
    let Some(result) = fields.next() else { return nil; };
    let return_type = env.mem.alloc_and_write_cstr(result).cast_const();
    let arg_types = fields.map(|ty| env.mem.alloc_and_write_cstr(ty).cast_const()).collect();
    let host_object = Box::new(NSMethodSignatureHostObject {
        return_type,
        arg_types,
    });
    let res = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, res)
}

- (NSUInteger)numberOfArguments {
    env.objc.borrow::<NSMethodSignatureHostObject>(this).arg_types.len().try_into().unwrap()
}

- (ConstPtr<u8>)getArgumentTypeAtIndex:(NSUInteger)idx {
    env.objc.borrow::<NSMethodSignatureHostObject>(this).arg_types.get(idx as usize).copied().unwrap_or_default()
}
- (ConstPtr<u8>)methodReturnType {
    env.objc.borrow::<NSMethodSignatureHostObject>(this).return_type
}
- (NSUInteger)methodReturnLength {
    let ty = env.objc.borrow::<NSMethodSignatureHostObject>(this).return_type;
    layout(env.mem.cstr_at(ty), 0).map_or(0, |(size, _)| size)
}
- (NSUInteger)frameLength {
    let args = &env.objc.borrow::<NSMethodSignatureHostObject>(this).arg_types;
    args.iter().fold(0u32, |total, &ty| {
        let size = layout(env.mem.cstr_at(ty), 0).map_or(0, |(size, _)| size);
        total.saturating_add(size.checked_next_multiple_of(4).unwrap_or(0))
    })
}
- (bool)isOneway {
    let ty = env.objc.borrow::<NSMethodSignatureHostObject>(this).return_type;
    env.mem.cstr_at(ty).starts_with(b"V")
}

- (())dealloc {
    let host_obj = env.objc.borrow::<NSMethodSignatureHostObject>(this);
    env.mem.free(host_obj.return_type.cast_mut().cast());
    for arg_type in &host_obj.arg_types {
        env.mem.free((*arg_type).cast_mut().cast());
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};
