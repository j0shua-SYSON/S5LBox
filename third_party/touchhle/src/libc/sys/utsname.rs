/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `sys/utsname.h`

use crate::dyld::FunctionExports;
use crate::environment::Environment;
use crate::export_c_func;
use crate::libc::errno::set_errno;
use crate::mem::{MutPtr, SafeRead};

const SYS_NAMELEN: usize = 256;

#[allow(non_camel_case_types)]
#[derive(Debug)]
#[repr(C, packed)]
struct utsname {
    sysname: [u8; SYS_NAMELEN],
    nodename: [u8; SYS_NAMELEN],
    release: [u8; SYS_NAMELEN],
    version: [u8; SYS_NAMELEN],
    machine: [u8; SYS_NAMELEN],
}
unsafe impl SafeRead for utsname {}

fn uname(env: &mut Environment, name: MutPtr<utsname>) -> i32 {
    use crate::libc::sysctl::{KERNEL_RELEASE, KERNEL_VERSION, MACHINE};
    if name.is_null() {
        set_errno(env, crate::libc::errno::EFAULT);
        return -1;
    }
    fn field(bytes: &[u8]) -> [u8; SYS_NAMELEN] {
        let mut value = [0; SYS_NAMELEN];
        value[..bytes.len()].copy_from_slice(bytes);
        value
    }
    env.mem.write(name, utsname {
        sysname: field(b"Darwin"),
        nodename: field(b"touchHLE"),
        release: field(KERNEL_RELEASE),
        version: field(KERNEL_VERSION),
        machine: field(MACHINE),
    });
    0
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(uname(_))];
