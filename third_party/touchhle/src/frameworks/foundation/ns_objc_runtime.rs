//! Things from `NSObjCRuntime.h`.

use super::{ns_string, NSUInteger};
use crate::abi::GuestArg;
use crate::dyld::{export_c_func, FunctionExports};
use crate::objc::{id, nil, Class, NSZonePtr, SEL};
use crate::Environment;

fn NSStringFromSelector(env: &mut Environment, selector: SEL) -> id {
    if selector.is_null() {
        return nil;
    }
    // TODO: caching?
    let string = selector.as_str(&env.mem).to_string();
    ns_string::from_rust_string(env, string)
}

fn NSSelectorFromString(env: &mut Environment, string: id) -> SEL {
    if string == nil {
        return <SEL as GuestArg>::from_regs(&[0]);
    }
    // TODO: avoid copy?
    let string = ns_string::to_rust_string(env, string);
    env.objc.register_host_selector(string.into(), &mut env.mem)
}

pub fn NSStringFromClass(env: &mut Environment, class: Class) -> id {
    if class.is_null() {
        return nil;
    }
    // TODO: caching?
    let string = env.objc.get_class_name(class).to_string();
    ns_string::from_rust_string(env, string)
}

fn NSClassFromString(env: &mut Environment, string: id) -> Class {
    if string == nil {
        return nil;
    }
    // TODO: avoid copy?
    let string = ns_string::to_rust_string(env, string);

    env.objc.lookup_class(&string, &mut env.mem).unwrap_or(nil)
}

fn NSAllocateObject(
    env: &mut Environment,
    class: Class,
    extra_bytes: NSUInteger,
    _zone: NSZonePtr,
) -> id {
    env.objc
        .allocate_guest_object(class, extra_bytes, &mut env.mem)
}

fn NSDeallocateObject(env: &mut Environment, object: id) {
    if object != nil {
        env.objc.dealloc_object(object, &mut env.mem);
    }
}

fn NSCopyObject(
    env: &mut Environment,
    object: id,
    extra_bytes: NSUInteger,
    _zone: NSZonePtr,
) -> id {
    env.objc.copy_object(object, extra_bytes, &mut env.mem)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(NSAllocateObject(_, _, _)),
    export_c_func!(NSDeallocateObject(_)),
    export_c_func!(NSCopyObject(_, _, _)),
    export_c_func!(NSStringFromSelector(_)),
    export_c_func!(NSSelectorFromString(_)),
    export_c_func!(NSClassFromString(_)),
    export_c_func!(NSStringFromClass(_)),
];
