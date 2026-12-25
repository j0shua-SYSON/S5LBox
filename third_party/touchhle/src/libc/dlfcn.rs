/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `dlfcn.h` (`dlopen()` and friends)

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, MutPtr, MutVoidPtr, Ptr};
use crate::{Environment, ThreadId};
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    image_names: HashMap<u32, ConstPtr<u8>>,
    symbol_names: HashMap<(u32, u32), ConstPtr<u8>>,
    errors: HashMap<ThreadId, (MutPtr<u8>, bool)>,
    handles: HashMap<MutVoidPtr, (&'static str, u32)>,
}

fn fail(env: &mut Environment, message: &str) -> MutVoidPtr {
    let current = env.current_thread;
    if let Some((old, _)) = env.libc_state.dlfcn.errors.remove(&current) {
        env.mem.free(old.cast());
    }
    let message = env.mem.alloc_and_write_cstr(message.as_bytes());
    env.libc_state.dlfcn.errors.insert(current, (message, true));
    Ptr::null()
}

fn dlerror(env: &mut Environment) -> ConstPtr<u8> {
    match env.libc_state.dlfcn.errors.get_mut(&env.current_thread) {
        Some((message, pending)) if *pending => {
            *pending = false;
            message.cast_const()
        }
        _ => Ptr::null(),
    }
}

const RTLD_DEFAULT: MutVoidPtr = Ptr::from_bits(-2 as _);

fn known_library(path: &str) -> Option<&'static str> {
    crate::dyld::DYLIB_LIST
        .iter()
        .find(|dylib| dylib.path == path || dylib.aliases.contains(&path))
        .map(|dylib| dylib.path)
}

fn dlopen(env: &mut Environment, path: ConstPtr<u8>, _mode: i32) -> MutVoidPtr {
    if path.is_null() {
        return RTLD_DEFAULT;
    }
    // TODO: dlopen() support for real dynamic libraries.
    let name = env.mem.cstr_at_utf8(path).unwrap();
    let Some(name) = known_library(name) else {
        let message = format!("dlopen: library is not loaded: {name}");
        return fail(env, &message);
    };
    for (handle, (existing, references)) in &mut env.libc_state.dlfcn.handles {
        if *existing == name {
            *references += 1;
            return *handle;
        }
    }
    let handle = env.mem.alloc(4).cast();
    env.libc_state.dlfcn.handles.insert(handle, (name, 1));
    handle
}

fn dlsym(env: &mut Environment, handle: MutVoidPtr, symbol: ConstPtr<u8>) -> MutVoidPtr {
    if handle.is_null() || symbol.is_null() {
        return fail(env, "dlsym: invalid handle or symbol");
    }
    if handle != RTLD_DEFAULT && !env.libc_state.dlfcn.handles.contains_key(&handle) {
        return fail(env, "dlsym: invalid handle");
    }
    // For some reason, the symbols passed to dlsym() don't have the leading _.
    let symbol = format!("_{}", env.mem.cstr_at_utf8(symbol).unwrap());
    if handle == RTLD_DEFAULT {
        for binary in env.bins.iter() {
            if let Some(&address) = binary.dynamic_symbols.get(&symbol) {
                return Ptr::from_bits(address);
            }
        }
    }
    // TODO: Symbol lookup should be scoped to the specific library requested,
    // where appropriate!
    let addr = env
        .dyld
        .create_proc_address(&mut env.mem, &mut env.cpu, &symbol);
    match addr {
        Ok(addr) => Ptr::from_bits(addr.addr_with_thumb_bit()),
        Err(()) => fail(env, &format!("dlsym: symbol not found: {symbol}")),
    }
}

fn dlclose(env: &mut Environment, handle: MutVoidPtr) -> i32 {
    if handle == RTLD_DEFAULT {
        return 0;
    }
    let Some((_, references)) = env.libc_state.dlfcn.handles.get_mut(&handle) else {
        fail(env, "dlclose: invalid handle");
        return -1;
    };
    *references -= 1;
    if *references == 0 {
        env.libc_state.dlfcn.handles.remove(&handle);
        env.mem.free(handle);
    }
    0 // success
}

// Only Mach-O files mapped into this guest are dyld images. HLE frameworks
// have no guest header or slide. No host mappings are visible to an app.
fn _dyld_image_count(env: &mut Environment) -> u32 {
    env.bins.len() as u32
}

fn _dyld_get_image_header(env: &mut Environment, index: u32) -> ConstPtr<u32> {
    env.bins
        .get(index as usize)
        .map_or(Ptr::null(), |bin| Ptr::from_bits(bin.header_address))
}

fn _dyld_get_image_vmaddr_slide(env: &mut Environment, index: u32) -> i32 {
    env.bins
        .get(index as usize)
        .map_or(0, |bin| bin.slide as i32)
}

fn _dyld_get_image_name(env: &mut Environment, index: u32) -> ConstPtr<u8> {
    let Some(bin) = env.bins.get(index as usize) else {
        return Ptr::null();
    };
    if let Some(&path) = env.libc_state.dlfcn.image_names.get(&index) {
        return path;
    }
    let path = env
        .mem
        .alloc_and_write_cstr(bin.path.as_bytes())
        .cast_const();
    env.libc_state.dlfcn.image_names.insert(index, path);
    path
}

/// Dl_info contains four pointers in the 32-bit guest ABI. Never pass the
/// query through to the native loader, even for host-implemented functions.
fn dladdr(env: &mut Environment, addr: ConstPtr<u8>, info: MutPtr<u32>) -> i32 {
    if info.is_null() || addr.is_null() {
        return 0;
    }
    let address = addr.to_bits();
    let Some(index) = env.bins.iter().position(|bin| {
        bin.mapped_segments
            .iter()
            .any(|segment| segment.contains(&address))
    }) else {
        return 0;
    };
    let bin = &env.bins[index];
    let base = bin.header_address;
    let mut symbol = 0;
    let mut symbol_name = Ptr::null();
    // A Thumb PC need not have the low bit set, even if its symbol does.
    if let Some((name, &value)) = bin
        .exported_symbols
        .iter()
        .filter(|(name, value)| {
            !name.is_empty()
                && (**value & !1) <= address
                && bin
                    .mapped_segments
                    .iter()
                    .any(|s| s.contains(&(**value & !1)))
        })
        .max_by_key(|(name, value)| (**value & !1, name.as_str()))
    {
        symbol = value & !1;
        let key = (index as u32, symbol);
        symbol_name = *env
            .libc_state
            .dlfcn
            .symbol_names
            .entry(key)
            .or_insert_with(|| {
                let name = name.strip_prefix('_').unwrap_or(name);
                env.mem.alloc_and_write_cstr(name.as_bytes()).cast_const()
            });
    }
    let path = _dyld_get_image_name(env, index as u32);
    for (offset, value) in [path.to_bits(), base, symbol_name.to_bits(), symbol]
        .into_iter()
        .enumerate()
    {
        env.mem.write(info + offset as u32, value);
    }
    1
}

fn _dyld_register_func_for_add_image(env: &mut Environment, callback: GuestFunction) {
    if callback.addr_with_thumb_bit() == 0 {
        return;
    }
    // dlopen returns handles to existing HLE libraries. All guest images are
    // loaded at startup, so registration delivers the entire set.
    for index in 0.._dyld_image_count(env) {
        let header = _dyld_get_image_header(env, index);
        let slide = _dyld_get_image_vmaddr_slide(env, index);
        if !header.is_null() {
            let (): () = callback.call_from_host(env, (header, slide));
        }
    }
}

fn _dyld_register_func_for_remove_image(_env: &mut Environment, _callback: GuestFunction) {
    // Guest images stay mapped for the lifetime of this runtime. Releasing
    // a host framework handle never unmaps an image or invokes a callback.
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_dyld_image_count()),
    export_c_func!(_dyld_get_image_header(_)),
    export_c_func!(_dyld_get_image_vmaddr_slide(_)),
    export_c_func!(_dyld_get_image_name(_)),
    export_c_func!(_dyld_register_func_for_add_image(_)),
    export_c_func!(_dyld_register_func_for_remove_image(_)),
    export_c_func!(dladdr(_, _)),
    export_c_func!(dlopen(_, _)),
    export_c_func!(dlsym(_, _)),
    export_c_func!(dlclose(_)),
    export_c_func!(dlerror()),
];
