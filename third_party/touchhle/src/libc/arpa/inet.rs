/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `arpa/inet.h` (Internet address manipulation routines)

use crate::dyld::FunctionExports;
use crate::libc::errno::{set_errno, EAFNOSUPPORT, EFAULT, ENOSPC};
use crate::libc::netdb::socklen_t;
use crate::libc::sys::socket::AF_INET;
use crate::mem::{ConstPtr, ConstVoidPtr, MutPtr, MutVoidPtr};
use crate::{export_c_func, Environment};
use std::net::{Ipv4Addr, Ipv6Addr};

// Guest Darwin address family. Literal conversion is independent of whether
// the host provides sockets of that family.
const AF_INET6: i32 = 30;

fn inet_addr(env: &mut Environment, src: ConstPtr<u8>) -> u32 {
    if src.is_null() {
        return u32::MAX;
    }
    env.mem
        .cstr_at_utf8(src)
        .ok()
        .and_then(|text| text.parse::<Ipv4Addr>().ok())
        .map_or(u32::MAX, |addr| u32::from_le_bytes(addr.octets()))
}

fn inet_ntop(
    env: &mut Environment,
    af: i32,
    src: ConstVoidPtr,
    dst: MutPtr<u8>,
    size: socklen_t,
) -> ConstPtr<u8> {
    if src.is_null() || dst.is_null() {
        set_errno(env, EFAULT);
        return ConstPtr::null();
    }
    let text = match af {
        AF_INET => {
            let octets: [u8; 4] = env.mem.bytes_at(src.cast(), 4).try_into().unwrap();
            Ipv4Addr::from(octets).to_string()
        }
        AF_INET6 => {
            let octets: [u8; 16] = env.mem.bytes_at(src.cast(), 16).try_into().unwrap();
            Ipv6Addr::from(octets).to_string()
        }
        _ => {
            set_errno(env, EAFNOSUPPORT);
            return ConstPtr::null();
        }
    };
    let len = text.len() as u32;
    if len >= size {
        set_errno(env, ENOSPC);
        return ConstPtr::null();
    }
    env.mem
        .bytes_at_mut(dst, len)
        .copy_from_slice(text.as_bytes());
    env.mem.write(dst + len, 0);
    dst.cast_const()
}

fn inet_pton(env: &mut Environment, af: i32, src: ConstPtr<u8>, dst: MutVoidPtr) -> i32 {
    if src.is_null() || dst.is_null() {
        set_errno(env, EFAULT);
        return -1;
    }
    let Ok(text) = env.mem.cstr_at_utf8(src) else {
        return 0;
    };
    // An app may try parsing a hostname before deciding how to resolve it.
    // Non-literals must leave the destination untouched.
    match af {
        AF_INET => {
            let Ok(addr) = text.parse::<Ipv4Addr>() else {
                return 0;
            };
            env.mem
                .bytes_at_mut(dst.cast(), 4)
                .copy_from_slice(&addr.octets());
        }
        AF_INET6 => {
            let Ok(addr) = text.parse::<Ipv6Addr>() else {
                return 0;
            };
            env.mem
                .bytes_at_mut(dst.cast(), 16)
                .copy_from_slice(&addr.octets());
        }
        _ => {
            set_errno(env, EAFNOSUPPORT);
            return -1;
        }
    }
    1
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(inet_addr(_)),
    export_c_func!(inet_ntop(_, _, _, _)),
    export_c_func!(inet_pton(_, _, _)),
];
