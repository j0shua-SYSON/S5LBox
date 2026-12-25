/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Objective-C runtime.
//!
//! Apple's [Programming with Objective-C](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/ProgrammingWithObjectiveC/Introduction/Introduction.html)
//! is a useful introduction to the language from a user's perspective.
//! There are further resources in the child modules of this module, but they
//! are more implementation-specific.
//!
//! The strategy for this emulator will be to provide our own implementations of
//! an Objective-C runtime and libraries for it (Foundation etc). These
//! implementations will be "host code": Rust code forming part of the emulator,
//! not emulated code. The runtime will need to be able to handle classes that
//! originate from the guest app, classes defined by the host, and sometimes
//! classes that are both (considering Objective-C's support for inheritance,
//! categories and dynamic class editing).

use crate::dyld::{
    export_c_func, export_c_func_aliased, ConstantExports, FunctionExports, HostConstant, HostDylib,
};
use crate::objc::messages::ThreadInitializer;
use crate::MutexId;
use std::collections::HashMap;

mod classes;
mod messages;
mod methods;
mod objects;
mod properties;
mod selectors;
mod synchronization;

pub use classes::{objc_classes, Class, ClassExports, ClassTemplate};
pub use messages::{
    autorelease, msg, msg_class, msg_send, msg_send_no_initialize, msg_send_no_type_checking,
    msg_send_super2, msg_super, objc_super, release, retain,
};
pub use methods::{HostIMP, IMP};
pub use objects::{
    id, impl_HostObject_with_superclass, nil, AnyHostObject, HostObject, TrivialHostObject,
};
pub use properties::todo_objc_setter;
pub use selectors::{selector, SEL};

use crate::mem::{ConstPtr, ConstVoidPtr};
use crate::Environment;
pub(crate) use classes::class_getMethodImplementation;
use classes::{
    class_getInstanceSize, class_getProperty, class_getSuperclass, class_replaceMethod,
    class_copyPropertyList, objc_getClass, objc_getClassList, property_getAttributes, property_getName,
    ClassHostObject, FakeClass, UnimplementedClass,
};
pub(crate) use messages::objc_msgSend;
use messages::{
    objc_msgSendSuper2, objc_msgSendSuper2_stret, objc_msgSend_stret, MsgSendSignature,
    MsgSendSuperSignature,
};
use methods::class_copyMethodList;
pub(crate) use methods::method_types;
use methods::{
    class_addMethod, class_getClassMethod, class_getInstanceMethod, method_exchangeImplementations,
    method_getArgumentType, method_getImplementation, method_getName, method_getNumberOfArguments,
    method_getReturnType, method_getTypeEncoding, method_list_t, method_setImplementation,
};
use objects::{objc_object, object_getClass, HostObjectEntry};
use properties::{
    class_copyIvarList, class_getInstanceVariable, ivar_getName, ivar_getOffset,
    ivar_getTypeEncoding, object_getIvar, object_setIvar,
};
use properties::{ivar_list_t, objc_copyStruct, objc_getProperty, objc_setProperty};
use selectors::{sel_getName, sel_isEqual, sel_registerName};
use synchronization::{objc_sync_enter, objc_sync_exit};

/// Typedef for `NSZone *`. This is a [fossil type] found in the signature of
/// `allocWithZone:` and similar methods. Its value is always ignored.
///
/// [fossil type]: https://en.wiktionary.org/wiki/fossil_word
pub type NSZonePtr = crate::mem::MutVoidPtr;

/// Main type holding Objective-C runtime state.
pub struct ObjC {
    /// Known selectors (interned method name strings).
    selectors: HashMap<String, SEL>,

    /// Mapping of known (guest) object pointers to their host objects.
    ///
    /// If an object isn't in this map, we will consider it not to exist.
    objects: HashMap<id, HostObjectEntry>,

    /// Known classes.
    ///
    /// Look at the `isa` to get the metaclass for a class.
    classes: HashMap<String, Class>,
    class_names: HashMap<Class, ConstPtr<u8>>,
    properties: HashMap<Class, Vec<classes::objc_property_t>>,

    /// Mutexes used in @synchronized blocks (objc_sync_enter/exit).
    sync_mutexes: HashMap<id, MutexId>,

    /// Mutexes for running the +initialize function.
    initializer_threads: HashMap<id, ThreadInitializer>,

    /// Temporary storage for optional type information when sending a message.
    /// Type information isn't part of the `objc_msgSend` ABI, so an alternative
    /// channel is needed.
    message_type_info: Option<(std::any::TypeId, &'static str)>,
    /// Callable guest addresses for host-backed Objective-C implementations.
    host_method_trampolines: HashMap<usize, crate::abi::GuestFunction>,
    /// Stable opaque handles identify the defining class and selector, even
    /// after the implementation is replaced or exchanged.
    method_handles: HashMap<(Class, SEL), ConstVoidPtr>,
    pub(crate) observations: crate::frameworks::foundation::ns_key_value_observing::State,
}

impl ObjC {
    pub fn new() -> ObjC {
        ObjC {
            selectors: HashMap::new(),
            objects: HashMap::new(),
            classes: HashMap::new(),
            class_names: HashMap::new(),
            properties: HashMap::new(),
            sync_mutexes: HashMap::new(),
            initializer_threads: HashMap::new(),
            message_type_info: None,
            host_method_trampolines: HashMap::new(),
            method_handles: HashMap::new(),
            observations: Default::default(),
        }
    }
}

// The Objective-C runtime owns the returned C strings for the lifetime of
// the class. Keep them stable across repeated lookups, including metaclasses.
fn class_getName(env: &mut Environment, class: Class) -> ConstPtr<u8> {
    if let Some(&name) = env.objc.class_names.get(&class) {
        return name;
    }
    let name = if class == nil {
        "nil"
    } else {
        env.objc.get_class_name(class)
    };
    let ptr = env.mem.alloc_and_write_cstr(name.as_bytes()).cast_const();
    env.objc.class_names.insert(class, ptr);
    ptr
}

fn object_getClassName(env: &mut Environment, object: id) -> ConstPtr<u8> {
    let class = object_getClass(env, object);
    class_getName(env, class)
}

fn class_respondsToSelector(env: &mut Environment, class: Class, selector: SEL) -> bool {
    !class.is_null() && !selector.is_null() && env.objc.class_has_method(class, selector)
}

pub const DYLIB: HostDylib = HostDylib {
    path: "/usr/lib/libobjc.A.dylib",
    aliases: &["/usr/lib/libobjc.dylib"],
    class_exports: &[],
    constant_exports: &[CONSTANTS],
    function_exports: &[FUNCTIONS],
};

const CONSTANTS: ConstantExports = &[
    // We don't use these in our Objective-C runtime, but exporting useless
    // symbols for these silences the warning about the unhandled relocation,
    // and avoids a linker error for the integration tests.
    ("__objc_empty_vtable", HostConstant::NullPtr),
    ("__objc_empty_cache", HostConstant::NullPtr),
];

/// Block support is iOS 4+, but it seems like Block Runtime Helpers
/// could still be called on even if minimal iOS version is set to 3.x?
///
/// ref. <https://clang.llvm.org/docs/Block-ABI-Apple.html#runtime-helper-functions>
fn _Block_object_dispose(_env: &mut Environment, object: ConstVoidPtr, flags: i32) {
    // `BLOCK_FIELD_IS_BYREF` flag defines an on stack structure holding
    // the __block variable. It is _probably_ safe to ignore.
    // TODO: properly implement for block support
    assert!(flags == 8); // BLOCK_FIELD_IS_BYREF
    log!(
        "Warning: Ignoring _Block_object_dispose({:?}, BLOCK_FIELD_IS_BYREF)",
        object
    );
}

const FUNCTIONS: FunctionExports = &[
    export_c_func!(class_getInstanceSize(_)),
    export_c_func!(class_getSuperclass(_)),
    export_c_func!(class_getProperty(_, _)),
    export_c_func!(class_copyPropertyList(_, _)),
    export_c_func!(property_getName(_)),
    export_c_func!(property_getAttributes(_)),
    export_c_func!(objc_getClassList(_, _)),
    export_c_func!(class_getMethodImplementation(_, _)),
    export_c_func!(class_replaceMethod(_, _, _, _)),
    export_c_func!(class_addMethod(_, _, _, _)),
    export_c_func!(class_getInstanceMethod(_, _)),
    export_c_func!(class_copyMethodList(_, _)),
    export_c_func!(class_respondsToSelector(_, _)),
    export_c_func!(class_getClassMethod(_, _)),
    export_c_func!(method_getName(_)),
    export_c_func!(method_getImplementation(_)),
    export_c_func!(method_getTypeEncoding(_)),
    export_c_func!(method_getNumberOfArguments(_)),
    export_c_func!(method_getArgumentType(_, _, _, _)),
    export_c_func!(method_getReturnType(_, _, _)),
    export_c_func!(method_setImplementation(_, _)),
    export_c_func!(method_exchangeImplementations(_, _)),
    export_c_func!(objc_msgSend(_, _)),
    export_c_func!(objc_msgSend_stret(_, _, _)),
    export_c_func!(objc_msgSendSuper2(_, _)),
    export_c_func!(objc_msgSendSuper2_stret(_, _, _)),
    export_c_func!(objc_getClass(_)),
    export_c_func!(class_getInstanceVariable(_, _)),
    export_c_func!(class_copyIvarList(_, _)),
    export_c_func!(ivar_getName(_)),
    export_c_func!(ivar_getTypeEncoding(_)),
    export_c_func!(ivar_getOffset(_)),
    export_c_func!(object_getIvar(_, _)),
    export_c_func!(object_setIvar(_, _, _)),
    export_c_func!(objc_getProperty(_, _, _, _)),
    export_c_func!(objc_setProperty(_, _, _, _, _, _)),
    export_c_func!(objc_copyStruct(_, _, _, _, _)),
    export_c_func!(objc_sync_enter(_)),
    export_c_func!(objc_sync_exit(_)),
    export_c_func!(object_getClass(_)),
    export_c_func!(class_getName(_)),
    export_c_func!(object_getClassName(_)),
    export_c_func!(sel_registerName(_)),
    export_c_func!(sel_getName(_)),
    export_c_func!(sel_isEqual(_, _)),
    // Apple's runtime defines these two registration functions identically.
    export_c_func_aliased!("sel_getUid", sel_registerName(_)),
    export_c_func!(_Block_object_dispose(_, _)),
];
